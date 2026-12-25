use std::str::FromStr;

use crate::*;
use protos::{BudgetAccess, DelimiterGlyph, ExtentAccess, Position, PositionAccess};

pub trait DatomForming {
    fn datom_form(&self, path: Path) -> Result<Datom, Error>;
}

const MAXIMUM_FORMING_DEPTH: Integer = 4_096;

enum Forming<'a> {
    Visit(&'a protos::Protos, Path, Integer),
    Enclosed(Path, fn(Vec<Datom>) -> Form, usize),
    Headed(Path, protos::Symbol),
}
struct Former<'a> {
    work: Vec<Forming<'a>>,
    values: Vec<Datom>,
}
trait FormingDatoms<'a> {
    fn form(root: &'a protos::Protos, path: Path) -> Result<Datom, Error>;
    fn reject_parentheses(path: Path) -> Error;
    fn reject_guillemets(path: Path, content: &str) -> Error;
    fn check_retained(root: &'a protos::Protos, path: &Path) -> Result<(), Error>;
}
impl<'a> FormingDatoms<'a> for Former<'a> {
    fn form(root: &'a protos::Protos, path: Path) -> Result<Datom, Error> {
        let mut former = Self {
            work: vec![Forming::Visit(root, path, 0)],
            values: Vec::new(),
        };
        while let Some(work) = former.work.pop() {
            match work {
                Forming::Visit(protos, path, depth) => {
                    if depth >= MAXIMUM_FORMING_DEPTH {
                        return Err(Error {
                            layer: ErrorLayer::Datom,
                            path,
                            kind: ErrorKind::Budget,
                        });
                    }
                    match protos {
                        protos::Protos::Bare { text, .. } => former.values.push(Datom {
                            path,
                            form: Form::Bare(text.clone()),
                        }),
                        protos::Protos::Opaque { content, .. } if content.is_bare_string() => {
                            return Err(Self::reject_guillemets(path, content));
                        }
                        protos::Protos::Opaque { content, .. } => former.values.push(Datom {
                            path,
                            form: Form::String(content.clone()),
                        }),
                        protos::Protos::Enclosed {
                            enclosure: protos::Enclosure::Yielding,
                            ..
                        } => return Err(Self::reject_parentheses(path)),
                        protos::Protos::Enclosed {
                            enclosure:
                                enclosure @ (protos::Enclosure::Articulated
                                | protos::Enclosure::Orderly
                                | protos::Enclosure::Ceremonial),
                            children,
                            ..
                        } => {
                            let form: fn(Vec<Datom>) -> Form = match enclosure {
                                protos::Enclosure::Articulated => Form::Struct,
                                protos::Enclosure::Orderly => Form::Vector,
                                _ => Form::Map,
                            };
                            former
                                .work
                                .push(Forming::Enclosed(path.clone(), form, children.len()));
                            for (index, child) in children.iter().enumerate().rev() {
                                former.work.push(Forming::Visit(
                                    child,
                                    path.child(index as Integer),
                                    depth + 1,
                                ));
                            }
                        }
                        protos::Protos::Enclosed {
                            enclosure:
                                enclosure @ (protos::Enclosure::Directional
                                | protos::Enclosure::Formal
                                | protos::Enclosure::Echoing
                                | protos::Enclosure::Faceted
                                | protos::Enclosure::Shielded
                                | protos::Enclosure::Nested
                                | protos::Enclosure::Glancing
                                | protos::Enclosure::Enveloping),
                            ..
                        } => {
                            return Err(Error {
                                layer: ErrorLayer::Datom,
                                path,
                                kind: ErrorKind::Form {
                                    expected: "Datom enclosure".into(),
                                    found: format!("{enclosure:?}"),
                                },
                            });
                        }
                        protos::Protos::Headed {
                            constraints: Some(_),
                            ..
                        } => {
                            return Err(Error {
                                layer: ErrorLayer::Datom,
                                path,
                                kind: ErrorKind::Form {
                                    expected: "unqualified Variant".into(),
                                    found: "qualified head".into(),
                                },
                            });
                        }
                        protos::Protos::Headed {
                            head,
                            constraints: None,
                            separator: protos::Separator::Period,
                            body,
                            ..
                        } => {
                            former
                                .work
                                .push(Forming::Headed(path.clone(), head.clone()));
                            former
                                .work
                                .push(Forming::Visit(body, path.child(1), depth + 1));
                        }
                        protos::Protos::Headed { .. } => {
                            Self::check_retained(protos, &path)?;
                            former.values.push(Datom {
                                path,
                                form: Form::Bare(protos::Textualizable::textualize(protos)),
                            });
                        }
                    }
                }
                Forming::Enclosed(path, form, count) => {
                    let children = former.values.split_off(former.values.len() - count);
                    former.values.push(Datom {
                        path,
                        form: form(children),
                    });
                }
                Forming::Headed(path, head) => {
                    let body = former.values.pop().expect("formed headed body");
                    former.values.push(Datom {
                        path,
                        form: Form::FormVariant(FormVariant {
                            symbol: head,
                            datom: Box::new(body),
                        }),
                    });
                }
            }
        }
        Ok(former.values.pop().expect("formed root"))
    }

    fn reject_parentheses(path: Path) -> Error {
        Error {
            layer: ErrorLayer::Datom,
            path,
            kind: ErrorKind::Form {
                expected: "Datom boundary".into(),
                found: "Parentheses".into(),
            },
        }
    }

    // A string that can stand bare is refused in guillemets, whatever type its
    // position reads: the refusal names it and says how it is written.
    fn reject_guillemets(path: Path, content: &str) -> Error {
        Error {
            layer: ErrorLayer::Datom,
            path,
            kind: ErrorKind::Value {
                expected: "a string without a space is written bare, not in guillemets".into(),
                value: content.to_owned(),
            },
        }
    }

    // A non-period head retains its subtree as one Bare position. Inspect
    // those nodes before projection so this does not hide a refused boundary.
    fn check_retained(root: &'a protos::Protos, path: &Path) -> Result<(), Error> {
        let mut work = vec![root];
        while let Some(node) = work.pop() {
            match node {
                protos::Protos::Enclosed {
                    enclosure: protos::Enclosure::Yielding,
                    ..
                } => return Err(Self::reject_parentheses(path.clone())),
                protos::Protos::Headed {
                    constraints, body, ..
                } => {
                    work.push(body);
                    work.extend(constraints.as_deref());
                }
                protos::Protos::Enclosed { children, .. } => work.extend(children),
                protos::Protos::Bare { .. } | protos::Protos::Opaque { .. } => {}
            }
        }
        Ok(())
    }
}
impl DatomForming for protos::Protos {
    fn datom_form(&self, path: Path) -> Result<Datom, Error> {
        Former::form(self, path)
    }
}

/// Which strings stand bare: the one rule, for writing and for reading. A
/// string that holds whitespace or a delimiter glyph, or nothing, is written in
/// guillemets; every other is written bare and refused in guillemets.
pub(crate) trait BareStringSyntax {
    fn is_bare_string(&self) -> bool;
}

impl BareStringSyntax for str {
    fn is_bare_string(&self) -> bool {
        !self.is_empty()
            && !self
                .chars()
                .any(|character| character.is_whitespace() || character.is_protos_delimiter())
    }
}

impl Datomizable for String {
    fn datomize(&self, at: Path) -> Datom {
        let form = if self.is_bare_string() {
            Form::Bare(self.clone())
        } else {
            Form::String(self.clone())
        };
        Datom { path: at, form }
    }
}
impl Composing for String {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        datom.compose_bare_string(budget)
    }
}

trait BareStringComposing {
    fn compose_bare_string(&self, budget: &mut Budget) -> Result<String, Error>;
}

impl BareStringComposing for Datom {
    fn compose_bare_string(&self, budget: &mut Budget) -> Result<String, Error> {
        let mut current = self;
        let mut depth = budget.depth;
        let mut value = String::new();
        loop {
            budget.spend(&current.path)?;
            let text = match &current.form {
                Form::String(text) if value.is_empty() => {
                    return Ok(text.clone());
                }
                Form::Bare(text) => text,
                Form::FormVariant(FormVariant {
                    symbol: head,
                    datom: body,
                }) => {
                    if depth >= budget.maximum_depth {
                        return Err(Error::composition(body.path.clone(), ErrorKind::Budget));
                    }
                    depth += 1;
                    if !head.0.is_bare_string() {
                        return Err(Error::composition(
                            current.path.clone(),
                            ErrorKind::Form {
                                expected: "String".into(),
                                found: "Variant".into(),
                            },
                        ));
                    }
                    value.push_str(&head.0);
                    value.push('.');
                    current = body;
                    continue;
                }
                found => {
                    return Err(Error::composition(
                        current.path.clone(),
                        ErrorKind::Form {
                            expected: "String".into(),
                            found: found.form_name().to_owned(),
                        },
                    ));
                }
            };
            if !text.is_bare_string() {
                return Err(Error::composition(
                    current.path.clone(),
                    ErrorKind::Form {
                        expected: "bare String".into(),
                        found: current.form.form_name().to_owned(),
                    },
                ));
            }
            value.push_str(text);
            return Ok(value);
        }
    }
}
impl Datomizable for i64 {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at,
            form: Form::Bare(self.to_string()),
        }
    }
}
impl Composing for i64 {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        Self::scalar(datom, budget)
    }
}
impl Datomizable for bool {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at,
            form: Form::Bare(if *self { "True".into() } else { "False".into() }),
        }
    }
}
impl Composing for bool {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        Self::scalar(datom, budget)
    }
}

impl<T: Datomizable> Datomizable for Vec<T> {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at.clone(),
            form: Form::Vector(
                self.iter()
                    .enumerate()
                    .map(|(index, value)| value.datomize(at.child(index as Integer)))
                    .collect(),
            ),
        }
    }
}
impl<T: Composing> Composing for Vec<T> {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        let children = match &datom.form {
            Form::Vector(children) => children,
            found => {
                return Err(Error {
                    layer: ErrorLayer::Composition,
                    path: datom.path.clone(),
                    kind: ErrorKind::Form {
                        expected: "Vector".into(),
                        found: found.form_name().to_owned(),
                    },
                });
            }
        };
        children.iter().map(|child| child.compose(budget)).collect()
    }
}

impl<T: Datomizable> Datomizable for Box<T> {
    fn datomize(&self, at: Path) -> Datom {
        self.as_ref().datomize(at)
    }
}
impl<T: Composing> Composing for Box<T> {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        Ok(Box::new(datom.compose(budget)?))
    }
}

pub trait Variantizing {
    fn named_variant(self, at: Path, name: &str) -> Datom;
    fn variant(&self, budget: &mut Budget, expected: &'static str)
    -> Result<(&str, &Datom), Error>;
}
impl Variantizing for Datom {
    fn named_variant(self, at: Path, name: &str) -> Datom {
        Datom {
            path: at,
            form: Form::FormVariant(FormVariant {
                symbol: Symbol(name.to_owned()),
                datom: Box::new(self),
            }),
        }
    }
    fn variant(
        &self,
        budget: &mut Budget,
        expected: &'static str,
    ) -> Result<(&str, &Datom), Error> {
        budget.spend(&self.path)?;
        match &self.form {
            Form::FormVariant(FormVariant { symbol, datom }) => Ok((&symbol.0, datom)),
            found => Err(Error {
                layer: ErrorLayer::Composition,
                path: self.path.clone(),
                kind: ErrorKind::Form {
                    expected: expected.to_owned(),
                    found: found.form_name().to_owned(),
                },
            }),
        }
    }
}
impl<T: Datomizable> Datomizable for Option<T> {
    fn datomize(&self, at: Path) -> Datom {
        match self {
            Some(value) => value
                .datomize(at.child(1))
                .named_variant(at.clone(), "Some"),
            None => Datom {
                path: at,
                form: Form::Bare("None".to_owned()),
            },
        }
    }
}
impl<T: Composing> Composing for Option<T> {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        if let Form::Bare(head) = &datom.form {
            budget.spend(&datom.path)?;
            return if head == "None" {
                Ok(None)
            } else {
                Err(Error {
                    layer: ErrorLayer::Composition,
                    path: datom.path.clone(),
                    kind: ErrorKind::Variant {
                        expected: "Option".into(),
                        found: head.clone(),
                    },
                })
            };
        }
        let (head, body) = datom.variant(budget, "Variant")?;
        match head {
            "Some" => Ok(Some(body.compose(budget)?)),
            found => Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Variant {
                    expected: "Option".into(),
                    found: found.to_owned(),
                },
            }),
        }
    }
}
impl<T: Datomizable, E: Datomizable> Datomizable for Result<T, E> {
    fn datomize(&self, at: Path) -> Datom {
        match self {
            Ok(value) => value.datomize(at.child(1)).named_variant(at.clone(), "Ok"),
            Err(value) => value.datomize(at.child(1)).named_variant(at.clone(), "Err"),
        }
    }
}
impl<T: Composing, E: Composing> Composing for Result<T, E> {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        let (head, body) = datom.variant(budget, "Variant")?;
        match head {
            "Ok" => Ok(Ok(body.compose(budget)?)),
            "Err" => Ok(Err(body.compose(budget)?)),
            found => Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Variant {
                    expected: "Result".into(),
                    found: found.to_owned(),
                },
            }),
        }
    }
}

impl Datomizable for protos::Position {
    fn datomize(&self, at: Path) -> Datom {
        Integer::try_from(self.get())
            .expect("Position is bounded by i64::MAX")
            .datomize(at)
    }
}
impl Composing for protos::Position {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        let position: Integer = datom.compose(budget)?;
        let position = usize::try_from(position).map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: datom.path.clone(),
            kind: ErrorKind::Value {
                expected: "non-negative bounded position".into(),
                value: position.to_string(),
            },
        })?;
        Self::try_from(position).map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: datom.path.clone(),
            kind: ErrorKind::Value {
                expected: "non-negative bounded position".into(),
                value: position.to_string(),
            },
        })
    }
}

impl Datomizable for protos::Extent {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at.clone(),
            form: Form::Struct(vec![
                Integer::try_from(self.start().get())
                    .expect("Position is bounded by i64::MAX")
                    .datomize(at.child(0)),
                Integer::try_from(self.end().get())
                    .expect("Position is bounded by i64::MAX")
                    .datomize(at.child(1)),
            ]),
        }
    }
}
impl Composing for protos::Extent {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        let (start, end): (i64, i64) = datom.compose_positions(budget)?;
        let Form::Struct(positions) = &datom.form else {
            unreachable!("compose_positions accepted an Extent struct")
        };
        let start: usize = start.try_into().map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: positions[0].path.clone(),
            kind: ErrorKind::Value {
                expected: "non-negative extent".into(),
                value: start.to_string(),
            },
        })?;
        let end: usize = end.try_into().map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: positions[1].path.clone(),
            kind: ErrorKind::Value {
                expected: "non-negative extent".into(),
                value: end.to_string(),
            },
        })?;
        let start = Position::try_from(start).map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: positions[0].path.clone(),
            kind: ErrorKind::Value {
                expected: "bounded extent position".into(),
                value: start.to_string(),
            },
        })?;
        let end = Position::try_from(end).map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: positions[1].path.clone(),
            kind: ErrorKind::Value {
                expected: "bounded extent position".into(),
                value: end.to_string(),
            },
        })?;
        protos::Extent::new(start, end).map_err(|reversed| Error {
            layer: ErrorLayer::Composition,
            path: positions[1].path.clone(),
            kind: ErrorKind::Value {
                expected: "extent end at or after start".into(),
                value: reversed.end.get().to_string(),
            },
        })
    }
}

impl Datomizable for protos::Separator {
    fn datomize(&self, at: Path) -> Datom {
        let name = match self {
            Self::Period => "Period",
            Self::Exclamation => "Exclamation",
            Self::Colon => "Colon",
        };
        Datom {
            path: at,
            form: Form::Bare(name.to_owned()),
        }
    }
}
impl Composing for protos::Separator {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        match &datom.form {
            Form::Bare(name) if name == "Period" => Ok(Self::Period),
            Form::Bare(name) if name == "Exclamation" => Ok(Self::Exclamation),
            Form::Bare(name) if name == "Colon" => Ok(Self::Colon),
            Form::Bare(name) => Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Variant {
                    expected: "Separator".into(),
                    found: name.clone(),
                },
            }),
            found => Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Form {
                    expected: "Separator".into(),
                    found: found.form_name().to_owned(),
                },
            }),
        }
    }
}

macro_rules! delimiter_names {
    ($($name:ident),+ $(,)?) => {
        impl Datomizable for protos::Delimiter {
            fn datomize(&self, at: Path) -> Datom {
                let name = match self {
                    $(Self::$name => stringify!($name),)+
                };
                Datom {
                    path: at,
                    form: Form::Bare(name.to_owned()),
                }
            }
        }

        impl Composing for protos::Delimiter {
            fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
                budget.spend(&datom.path)?;
                let Form::Bare(name) = &datom.form else {
                    return Err(Error::composition(
                        datom.path.clone(),
                        ErrorKind::Form {
                            expected: "Delimiter".into(),
                            found: datom.form.form_name().to_owned(),
                        },
                    ));
                };
                match name.as_str() {
                    $(stringify!($name) => Ok(Self::$name),)+
                    _ => Err(Error::composition(
                        datom.path.clone(),
                        ErrorKind::Variant {
                            expected: "Delimiter".into(),
                            found: name.clone(),
                        },
                    )),
                }
            }
        }
    };
}

delimiter_names!(
    Brace,
    Bracket,
    WhiteBracket,
    Angle,
    Guillemet,
    Parenthesis,
    MathAngle,
    WhiteTortoiseShell,
    DoubleAngle,
    SingleGuillemet,
    WhiteBrace,
    WhiteParenthesis,
);

impl Datomizable for protos::Symbol {
    fn datomize(&self, at: Path) -> Datom {
        self.0.datomize(at)
    }
}
impl Composing for protos::Symbol {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        Ok(Self(String::compose(datom, budget)?))
    }
}

impl Datomizable for protos::ReaderBudget {
    fn datomize(&self, at: Path) -> Datom {
        Integer::try_from(self.remaining())
            .expect("ReaderBudget is bounded by i64::MAX")
            .datomize(at)
    }
}
impl Composing for protos::ReaderBudget {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        let remaining: Integer = datom.compose(budget)?;
        let remaining: usize = remaining.try_into().map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: datom.path.clone(),
            kind: ErrorKind::Value {
                expected: "non-negative reader budget".into(),
                value: remaining.to_string(),
            },
        })?;
        Self::try_from(remaining).map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: datom.path.clone(),
            kind: ErrorKind::Value {
                expected: "bounded reader budget".into(),
                value: remaining.to_string(),
            },
        })
    }
}

impl Datomizable for protos::Problem {
    fn datomize(&self, at: Path) -> Datom {
        match self {
            Self::Empty
            | Self::Multiple
            | Self::MissingHead
            | Self::MissingBody
            | Self::Budget
            | Self::Depth => {
                let name = match self {
                    Self::Empty => "Empty",
                    Self::Multiple => "Multiple",
                    Self::MissingHead => "MissingHead",
                    Self::MissingBody => "MissingBody",
                    Self::Budget => "Budget",
                    Self::Depth => "Depth",
                    _ => unreachable!(),
                };
                Datom {
                    path: at,
                    form: Form::Bare(name.to_owned()),
                }
            }
            Self::Unclosed(delimiter) => delimiter
                .datomize(at.child(1))
                .named_variant(at, "Unclosed"),
            Self::Unexpected(character) => character
                .to_string()
                .datomize(at.child(1))
                .named_variant(at, "Unexpected"),
        }
    }
}
impl Composing for protos::Problem {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        if let Form::Bare(name) = &datom.form {
            budget.spend(&datom.path)?;
            return match name.as_str() {
                "Empty" => Ok(Self::Empty),
                "Multiple" => Ok(Self::Multiple),
                "MissingHead" => Ok(Self::MissingHead),
                "MissingBody" => Ok(Self::MissingBody),
                "Budget" => Ok(Self::Budget),
                "Depth" => Ok(Self::Depth),
                _ => Err(Error {
                    layer: ErrorLayer::Composition,
                    path: datom.path.clone(),
                    kind: ErrorKind::Variant {
                        expected: "Problem".into(),
                        found: name.clone(),
                    },
                }),
            };
        }
        let (head, body) = datom.variant(budget, "Problem")?;
        if head == "Unclosed" {
            return body.compose(budget).map(Self::Unclosed);
        }
        if head != "Unexpected" {
            return Err(Error::composition(
                datom.path.clone(),
                ErrorKind::Variant {
                    expected: "Problem".into(),
                    found: head.to_owned(),
                },
            ));
        }
        let character: String = body.compose(budget)?;
        let mut characters = character.chars();
        let Some(character) = characters.next().filter(|_| characters.next().is_none()) else {
            return Err(Error {
                layer: ErrorLayer::Composition,
                path: body.path.clone(),
                kind: ErrorKind::Value {
                    expected: "one character".into(),
                    value: character,
                },
            });
        };
        Ok(Self::Unexpected(character))
    }
}

impl Datomizable for protos::Error {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at.clone(),
            form: Form::Struct(vec![
                self.extent.datomize(at.child(0)),
                self.problem.datomize(at.child(1)),
            ]),
        }
    }
}
impl Composing for protos::Error {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        datom.compose_positions(budget)
    }
}
impl Compositional for protos::Error {
    const ARITY: Integer = 2;
    fn from_positions(mut positions: Positions<'_>) -> Result<Self, Error> {
        Ok(Self {
            extent: positions.position()?,
            problem: positions.position()?,
        })
    }
}

pub trait Scalar: Sized {
    fn scalar(datom: &Datom, budget: &mut Budget) -> Result<Self, Error>;
}
impl Scalar for String {
    fn scalar(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        match &datom.form {
            Form::Bare(value) | Form::String(value) => Ok(value.clone()),
            found => Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Form {
                    expected: "String".into(),
                    found: found.form_name().to_owned(),
                },
            }),
        }
    }
}
impl Scalar for i64 {
    fn scalar(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        let value = match &datom.form {
            Form::Bare(value) => value,
            found => {
                return Err(Error {
                    layer: ErrorLayer::Composition,
                    path: datom.path.clone(),
                    kind: ErrorKind::Form {
                        expected: "Bare".into(),
                        found: found.form_name().to_owned(),
                    },
                });
            }
        };
        if value.starts_with('+')
            || value.starts_with("-0")
            || (value.len() > 1 && value.starts_with('0'))
        {
            return Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Value {
                    expected: "Integer".into(),
                    value: value.clone(),
                },
            });
        }
        i64::from_str(value).map_err(|_| Error {
            layer: ErrorLayer::Composition,
            path: datom.path.clone(),
            kind: ErrorKind::Value {
                expected: "Integer".into(),
                value: value.clone(),
            },
        })
    }
}
impl Scalar for bool {
    fn scalar(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        match &datom.form {
            Form::Bare(value) if value == "True" => Ok(true),
            Form::Bare(value) if value == "False" => Ok(false),
            Form::Bare(value) => Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Value {
                    expected: "Boolean".into(),
                    value: value.clone(),
                },
            }),
            found => Err(Error {
                layer: ErrorLayer::Composition,
                path: datom.path.clone(),
                kind: ErrorKind::Form {
                    expected: "Bare".into(),
                    found: found.form_name().to_owned(),
                },
            }),
        }
    }
}
