use crate::composition::BareStringSyntax;
use crate::{Datom, Form, FormVariant};
use protos::ExtentAccess;

pub(crate) trait Projecting {
    fn project(&self) -> protos::Protos;
}

enum Build<'a> {
    Visit(&'a Datom),
    Enclosed(protos::Enclosure, usize),
    Headed(protos::Symbol),
}

trait Building<'a> {
    fn build(root: &'a Datom) -> protos::Protos;
}
struct Builder<'a> {
    work: Vec<Build<'a>>,
    values: Vec<protos::Protos>,
}
impl<'a> Building<'a> for Builder<'a> {
    fn build(root: &'a Datom) -> protos::Protos {
        let mut builder = Self {
            work: vec![Build::Visit(root)],
            values: Vec::new(),
        };
        while let Some(job) = builder.work.pop() {
            match job {
                Build::Visit(datom) => match &datom.form {
                    Form::Bare(text) => builder.values.push(protos::Protos::Bare {
                        extent: protos::Extent::from_offsets(0, 0),
                        text: text.clone(),
                    }),
                    Form::String(content) if content.is_bare_string() => {
                        builder.values.push(protos::Protos::Bare {
                            extent: protos::Extent::from_offsets(0, 0),
                            text: content.clone(),
                        })
                    }
                    Form::String(content) => builder.values.push(protos::Protos::Opaque {
                        extent: protos::Extent::from_offsets(0, 0),
                        content: content.clone(),
                    }),
                    Form::FormVariant(FormVariant {
                        symbol: head,
                        datom: body,
                    }) => {
                        builder.work.push(Build::Headed(head.clone()));
                        builder.work.push(Build::Visit(body));
                    }
                    Form::Struct(children) | Form::Vector(children) | Form::Map(children) => {
                        let enclosure = match &datom.form {
                            Form::Struct(_) => protos::Enclosure::Articulated,
                            Form::Vector(_) => protos::Enclosure::Orderly,
                            _ => protos::Enclosure::Ceremonial,
                        };
                        builder
                            .work
                            .push(Build::Enclosed(enclosure, children.len()));
                        builder.work.extend(children.iter().rev().map(Build::Visit));
                    }
                },
                Build::Enclosed(enclosure, count) => {
                    let children = builder.values.split_off(builder.values.len() - count);
                    builder.values.push(protos::Protos::Enclosed {
                        extent: protos::Extent::from_offsets(0, 0),
                        enclosure,
                        children,
                    });
                }
                Build::Headed(head) => {
                    let body = Box::new(builder.values.pop().expect("projected headed body"));
                    builder.values.push(protos::Protos::Headed {
                        extent: protos::Extent::from_offsets(0, 0),
                        head,
                        constraints: None,
                        separator: protos::Separator::Period,
                        body,
                    });
                }
            }
        }
        builder.values.pop().expect("projected root")
    }
}

impl Projecting for Datom {
    fn project(&self) -> protos::Protos {
        use protos::Canonicalizable;
        let mut projected = Builder::build(self);
        projected.canonicalize();
        projected
    }
}
impl protos::Protosizable for Datom {
    type Output = protos::Protos;
    fn protosize(&self) -> Self::Output {
        self.project()
    }
}
