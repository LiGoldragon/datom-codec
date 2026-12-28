//! The composition layer's own contracts: budget, arity, variant shape, the
//! positional decimal, error paths, and the bare-string rule.

use datom_codec::{
    Actualizing, Branchable, Budget, Composable, Compositional, Datom, Datomizable, Decimal, Error,
    ErrorKind, ErrorLayer, Form, FormVariant, Path, Potential,
};
use protos::{Compactable, ExtentAccess, Protosizable, ReaderBudget, Textualizable};

fn budget(remaining: i64) -> Budget {
    Budget {
        remaining,
        reader: ReaderBudget::try_from(4_096).unwrap(),
        depth: 0,
        maximum_depth: 4_096,
    }
}

#[derive(Debug, PartialEq, Compositional, Datomizable)]
enum Shape {
    Unit,
    Empty(),
    Named {},
    Carrying(i64),
    Pair(i64, String),
}

#[derive(Debug, PartialEq, Compositional, Datomizable)]
struct Triple {
    first: String,
    second: i64,
    third: bool,
}

#[test]
fn bare_variants_spend_the_composition_budget() {
    let datom = Datom {
        path: Path::root(),
        form: Form::Bare("Unit".into()),
    };
    assert_eq!(
        datom.compose::<Shape>(&mut budget(1)).unwrap(),
        Shape::Unit,
        "a spent budget still composes one variant"
    );
    let error = datom.compose::<Shape>(&mut budget(0)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Budget);
}

#[test]
fn variants_carrying_nothing_round_trip_whatever_their_field_syntax() {
    for value in [Shape::Unit, Shape::Empty(), Shape::Named {}] {
        let text = value.datomize(Path::root()).protosize().textualize();
        let composed: Shape = Potential::from(text.as_str())
            .actualize(&mut budget(4))
            .unwrap_or_else(|error| panic!("{text} composes: {error:?}"));
        assert_eq!(composed, value);
    }
    assert_eq!(
        Shape::Empty()
            .datomize(Path::root())
            .protosize()
            .textualize(),
        "Empty"
    );
}

#[test]
fn a_struct_reports_its_declared_arity_at_its_own_path() {
    for count in [2usize, 4] {
        let error = Datom {
            path: vec![7],
            form: Form::Struct(
                (0..count)
                    .map(|index| Datom {
                        path: vec![7, index as i64],
                        form: Form::Bare("x".into()),
                    })
                    .collect(),
            ),
        }
        .compose::<Triple>(&mut budget(16))
        .unwrap_err();
        assert_eq!(error.path, vec![7]);
        assert_eq!(
            error.kind,
            ErrorKind::Arity {
                expected: 3,
                found: count as i64
            }
        );
    }
}

#[test]
fn integers_refuse_a_leading_plus() {
    assert_eq!(
        Potential::<i64>::from("4")
            .actualize(&mut budget(2))
            .unwrap(),
        4
    );
    let error = Potential::<i64>::from("+4")
        .actualize(&mut budget(2))
        .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Value {
            expected: "Integer".into(),
            value: "+4".into()
        }
    );
}

#[test]
fn a_decimal_is_read_by_its_position_and_never_by_its_content() {
    assert_eq!(
        Potential::<Decimal>::from("2.75")
            .actualize(&mut budget(4))
            .unwrap(),
        Decimal::try_from(2.75).unwrap()
    );
    assert_eq!(
        Potential::<Decimal>::from("-0.5")
            .actualize(&mut budget(4))
            .unwrap(),
        Decimal::try_from(-0.5).unwrap()
    );
    assert_eq!(
        Potential::<String>::from("2.75")
            .actualize(&mut budget(4))
            .unwrap(),
        "2.75",
        "the same text is a string where the position says string"
    );
    for text in ["2.75.15", "1.x", "3.", "007.5"] {
        assert!(
            Potential::<Decimal>::from(text)
                .actualize(&mut budget(8))
                .is_err(),
            "{text} is not a Decimal"
        );
    }
    let error = Potential::<i64>::from("2.75")
        .actualize(&mut budget(4))
        .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Form {
            expected: "Bare".into(),
            found: "Variant".into()
        }
    );
}

#[test]
fn text_for_a_non_finite_value_is_refused_as_a_decimal() {
    // No writer of ours can produce these any more -- `Decimal` cannot hold a
    // non-finite value -- but a peer's text is not ours, so the reader must
    // still refuse them by name.
    for text in ["NaN", "inf", "-inf"] {
        let error = Potential::<Decimal>::from(text)
            .actualize(&mut budget(4))
            .unwrap_err();
        assert!(
            matches!(error.kind, ErrorKind::Value { ref expected, .. } if expected == "Decimal"),
            "{text} refuses as a Decimal, got {error:?}"
        );
    }
}

#[test]
fn every_datomized_node_carries_the_path_it_sits_at() {
    let error = Error {
        layer: ErrorLayer::Protos,
        path: vec![1, 2],
        kind: ErrorKind::Structural(protos::Error {
            extent: protos::Extent::from_offsets(4, 5),
            problem: protos::Problem::Unclosed(protos::Delimiter::Guillemet),
        }),
    };
    let tree = error.datomize(Path::root());
    let mut mismatches: Vec<(Path, Path)> = Vec::new();
    let mut work = vec![&tree];
    while let Some(datom) = work.pop() {
        let at = &datom.path;
        let children: Vec<(Path, &Datom)> = match &datom.form {
            Form::Struct(children) | Form::Vector(children) => children
                .iter()
                .enumerate()
                .map(|(index, child)| (at.child(index as i64), child))
                .collect(),
            Form::FormVariant(FormVariant { datom, .. }) => vec![(at.child(1), datom.as_ref())],
            _ => Vec::new(),
        };
        for (expected, child) in children {
            if child.path != expected {
                mismatches.push((expected, child.path.clone()));
            }
            work.push(child);
        }
    }
    assert_eq!(mismatches, Vec::new());
}

#[test]
fn unclosed_errors_write_and_read_named_delimiters() {
    use protos::{Delimiter, Glyphing, Problem};

    for (name, delimiter) in [
        ("Brace", Delimiter::Brace),
        ("Bracket", Delimiter::Bracket),
        ("WhiteBracket", Delimiter::WhiteBracket),
        ("Angle", Delimiter::Angle),
        ("Guillemet", Delimiter::Guillemet),
        ("Parenthesis", Delimiter::Parenthesis),
        ("MathAngle", Delimiter::MathAngle),
        ("WhiteTortoiseShell", Delimiter::WhiteTortoiseShell),
        ("DoubleAngle", Delimiter::DoubleAngle),
        ("SingleGuillemet", Delimiter::SingleGuillemet),
        ("WhiteBrace", Delimiter::WhiteBrace),
        ("WhiteParenthesis", Delimiter::WhiteParenthesis),
    ] {
        let kind = Problem::Unclosed(delimiter);
        let text = format!("Unclosed.{name}");
        assert_eq!(kind.datomize(Path::root()).protosize().compact(), text);
        assert_eq!(
            Potential::<Problem>::from(text.as_str()).actualize(&mut budget(8)),
            Ok(kind.clone())
        );
        let opener = delimiter.opener().to_string();
        let error = Potential::<String>::from(opener.as_str())
            .actualize(&mut budget(8))
            .unwrap_err();
        let ErrorKind::Structural(ref source) = error.kind else {
            panic!("unclosed input must produce a structural error, got {error:?}");
        };
        assert_eq!(source.problem, kind);
        let answer = error.datomize(Path::root()).protosize().compact();
        assert_eq!(
            Potential::<Error>::from(answer.as_str()).actualize(&mut budget(32)),
            Ok(error)
        );
    }
    for text in ["Unclosed.«{»", "Unclosed.Unknown"] {
        let error = Potential::<Problem>::from(text)
            .actualize(&mut budget(8))
            .unwrap_err();
        assert_eq!(error.path, vec![1]);
        assert_eq!(error.layer, ErrorLayer::Composition);
    }
}

#[test]
fn a_bare_string_keeps_its_separators_unless_the_run_would_swallow_its_context() {
    for (value, canonical) in [
        ("a:b:c", "a:b:c"),
        ("gpt-5.6-luna", "gpt-5.6-luna"),
        ("https://example.org/a", "https://example.org/a"),
        ("a!b", "a!b"),
        ("Some.Ada", "Some.Ada"),
        ("5::7/128", "5::7/128"),
        (".a", ".a"),
        ("a.", "a."),
        ("a..b", "a..b"),
        ("a:.b", "a:.b"),
    ] {
        let value = value.to_owned();
        let text = value.datomize(Path::root()).protosize().textualize();
        assert_eq!(text, canonical, "canonical text of {value}");
        let composed: String = Potential::from(text.as_str())
            .actualize(&mut budget(16))
            .unwrap_or_else(|error| panic!("{text} composes: {error:?}"));
        assert_eq!(composed, value, "round trip of {text} at the root");

        let carried = Some(value.clone())
            .datomize(Path::root())
            .protosize()
            .textualize();
        assert_eq!(carried, format!("Some.{canonical}"));
        let composed: Option<String> = Potential::from(carried.as_str())
            .actualize(&mut budget(16))
            .unwrap_or_else(|error| panic!("{carried} composes: {error:?}"));
        assert_eq!(
            composed,
            Some(value),
            "round trip of {carried} inside a variant"
        );
    }
}

proptest::proptest! {
    /// The build → print → parse direction, the one the ascent actually uses.
    /// The backslash is in the alphabet now that the protos writer escapes it
    /// (protos 0.30.0).
    #[test]
    fn built_strings_round_trip_at_a_root_and_inside_a_variant(
        value in "[a-zA-Z0-9 .!:;/«»(){}\\[\\]<>_\\\\-]{0,24}"
    ) {
        let text = value.datomize(Path::root()).protosize().textualize();
        let composed: String = Potential::from(text.as_str())
            .actualize(&mut budget(256))
            .unwrap_or_else(|error| panic!("{text} composes: {error:?}"));
        proptest::prop_assert_eq!(&composed, &value);

        let carried = Some(value.clone())
            .datomize(Path::root())
            .protosize()
            .textualize();
        let composed: Option<String> = Potential::from(carried.as_str())
            .actualize(&mut budget(256))
            .unwrap_or_else(|error| panic!("{carried} composes: {error:?}"));
        proptest::prop_assert_eq!(composed, Some(value.clone()));

        let keyed = std::collections::BTreeMap::from([("key".to_owned(), Some(value.clone()))]);
        let text = keyed.datomize(Path::root()).protosize().textualize();
        let composed: std::collections::BTreeMap<String, Option<String>> =
            Potential::from(text.as_str())
                .actualize(&mut budget(256))
                .unwrap_or_else(|error| panic!("{text} composes: {error:?}"));
        proptest::prop_assert_eq!(composed, keyed);

        let keyed = std::collections::BTreeMap::from([("key".to_owned(), value)]);
        let text = keyed.datomize(Path::root()).protosize().textualize();
        let composed: std::collections::BTreeMap<String, String> = Potential::from(text.as_str())
            .actualize(&mut budget(256))
            .unwrap_or_else(|error| panic!("{text} composes: {error:?}"));
        proptest::prop_assert_eq!(composed, keyed);
    }

    /// Whatever a string holds, one of its two writings is read and the other
    /// refused: guillemets around what stands bare are never let through.
    #[test]
    fn one_string_has_one_writing(value in "[a-zA-Z0-9 .!:;/(){}\\[\\]<>_-]{0,24}") {
        let written = value.datomize(Path::root()).protosize().textualize();
        let guillemets = format!("«{value}»");
        let read = Potential::<String>::from(guillemets.as_str()).actualize(&mut budget(256));
        if written == guillemets {
            proptest::prop_assert_eq!(read, Ok(value));
        } else {
            proptest::prop_assert_eq!(&written, &value);
            proptest::prop_assert!(
                matches!(&read, Err(Error { kind: ErrorKind::Value { value: named, .. }, .. }) if named == &value),
                "{:?}",
                read
            );
        }
    }
}

#[test]
fn a_positional_type_states_its_arity_and_never_reads_the_tree() {
    assert_eq!(
        <Triple as Compositional>::ARITY,
        3,
        "the derive states the struct's positions on the type"
    );
    let whole = Triple {
        first: "a".into(),
        second: 2,
        third: true,
    };
    let datom = whole.datomize(Path::root());
    assert_eq!(
        datom.compose_positions::<Triple>(&mut budget(8)).unwrap(),
        whole,
        "a caller composes a positional type without naming its arity"
    );
    let Form::Struct(ref children) = datom.form else {
        panic!("a derived struct datomizes as a struct");
    };
    let short = Datom {
        path: Path::root(),
        form: Form::Struct(children[..2].to_vec()),
    };
    let error = short
        .compose_positions::<Triple>(&mut budget(8))
        .unwrap_err();
    assert_eq!(
        (error.layer, error.path, error.kind),
        (
            ErrorLayer::Composition,
            Path::root(),
            ErrorKind::Arity {
                expected: 3,
                found: 2
            }
        ),
        "the declared arity is refused once, at the struct's own path"
    );
}

#[test]
fn a_tuple_is_the_positional_type_a_multi_field_variant_payload_has_no_name_for() {
    assert_eq!(<(i64, String) as Compositional>::ARITY, 2);
    let value = Shape::Pair(7, "seven".into());
    let text = value.datomize(Path::root()).protosize().textualize();
    assert_eq!(text, "Pair.{ 7 seven }");
    let composed: Shape = Potential::from(text.as_str())
        .actualize(&mut budget(8))
        .unwrap_or_else(|error| panic!("{text} composes: {error:?}"));
    assert_eq!(composed, value);
    let error = Potential::<Shape>::from("Pair.{ 7 seven 7 }")
        .actualize(&mut budget(8))
        .unwrap_err();
    assert_eq!(
        (error.path, error.kind),
        (
            vec![1],
            ErrorKind::Arity {
                expected: 2,
                found: 3
            }
        ),
        "a variant payload's arity is refused at the payload's own path"
    );
}

#[test]
fn every_node_of_a_multi_field_variant_spends_the_composition_budget() {
    let text = Shape::Pair(7, "seven".into())
        .datomize(Path::root())
        .protosize()
        .textualize();
    for remaining in 0..4 {
        let error = Potential::<Shape>::from(text.as_str())
            .actualize(&mut budget(remaining))
            .unwrap_err();
        assert_eq!(
            error.kind,
            ErrorKind::Budget,
            "the variant head, its payload struct and its two positions are four nodes"
        );
    }
    assert_eq!(
        Potential::<Shape>::from(text.as_str())
            .actualize(&mut budget(4))
            .unwrap(),
        Shape::Pair(7, "seven".into())
    );
}

#[test]
fn a_decimal_holds_only_what_a_decimal_position_reads_back() {
    // The defect this closes (substrate-review D4): `f64::datomize` wrote
    // `NaN`, `inf` and `-inf` — text no Decimal position accepts — so the
    // writer produced, silently, what the reader refused. A Decimal cannot
    // hold such a value at all, so the writer can no longer be handed one.
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let refusal = Decimal::try_from(value)
            .expect_err("{value} has no datom text and must not become a Decimal");
        assert!(
            matches!(refusal.kind, ErrorKind::Value { ref expected, .. } if expected == "Decimal"),
            "{value} refuses as a Decimal, got {refusal:?}"
        );
    }
    // And what a Decimal does hold makes the round trip whole: every value
    // the ascent can write, the descent reads back as the same value.
    for value in [0.0, -0.0, 2.75, -0.5, 3.0, 1000.0, -0.125] {
        let decimal = Decimal::try_from(value).expect("a finite value is a Decimal");
        let text = decimal.datomize(Path::root()).protosize().textualize();
        assert_eq!(
            Potential::<Decimal>::from(text.as_str())
                .actualize(&mut budget(8))
                .unwrap_or_else(|error| panic!("{text} refused: {error:?}")),
            decimal,
            "{text} must read back as the decimal that wrote it"
        );
    }
    assert_eq!(
        Decimal::try_from(3.0)
            .unwrap()
            .datomize(Path::root())
            .protosize()
            .textualize(),
        "3.0",
        "a whole-valued decimal keeps its mandatory point"
    );
    assert_eq!(
        Decimal::try_from(-0.0).unwrap(),
        Decimal::try_from(0.0).unwrap(),
        "the sign of zero is not a distinction a decimal carries"
    );
}

#[derive(Debug, PartialEq, Compositional, Datomizable)]
struct Name(String);
#[derive(Debug, PartialEq, Compositional, Datomizable)]
enum Aspect {
    Mind,
    Psyche,
}
#[derive(Debug, PartialEq, Compositional, Datomizable)]
enum Layer {
    Tertiary,
    Secondary,
}
#[derive(Debug, PartialEq, Compositional, Datomizable)]
struct Address {
    aspect: Aspect,
    name: Name,
    layer: Layer,
}
#[derive(Debug, PartialEq, Compositional, Datomizable)]
enum Request {
    Launch(Address, Name, Name),
    End(Name),
}

#[test]
fn tuple_newtypes_use_the_inner_form_and_path() {
    let name: Name = Potential::from("flowNexus")
        .actualize(&mut budget(1))
        .unwrap();
    assert_eq!(name, Name("flowNexus".into()));
    let at = vec![3, 2];
    let datom = name.datomize(at.clone());
    assert_eq!(datom.path, at);
    assert_eq!(datom.form, Form::Bare("flowNexus".into()));
    assert_eq!(datom.protosize().textualize(), "flowNexus");
    let address: Address = Potential::from("{ Mind flowNexus Tertiary }")
        .actualize(&mut budget(16))
        .unwrap();
    assert_eq!(address.name, name);
    assert_eq!(
        address.datomize(Path::root()).protosize().compact(),
        "{ Mind flowNexus Tertiary }"
    );
    let text = "Launch.{ { Mind flowNexus Tertiary } «» «Report that this test flow started.» }";
    let launch: Request = Potential::from(text).actualize(&mut budget(32)).unwrap();
    assert_eq!(
        launch,
        Request::Launch(
            address,
            Name(String::new()),
            Name("Report that this test flow started.".into())
        )
    );
    assert_eq!(launch.datomize(Path::root()).protosize().compact(), text);
}

#[derive(Debug, PartialEq, Compositional, Datomizable)]
struct NamedField {
    name: Name,
}
#[derive(Debug, PartialEq, Compositional, Datomizable)]
struct Wrapped<T>(T);

#[test]
fn newtypes_delegate_containers_errors_and_budget_to_the_inner_type() {
    let wrapped: Wrapped<Vec<Name>> = Potential::from("[ flowNexus logosNexus ]")
        .actualize(&mut budget(3))
        .unwrap();
    let datom = wrapped.datomize(vec![4]);
    let Form::Vector(children) = &datom.form else {
        panic!("the inner vector supplies the form")
    };
    assert_eq!(children[0].path, vec![4, 0]);
    assert_eq!(children[1].path, vec![4, 1]);
    assert!(datom.compose::<Wrapped<Vec<Name>>>(&mut budget(2)).is_err());
    let error = Datom {
        path: vec![4, 1],
        form: Form::Bare("x".into()),
    }
    .compose::<Wrapped<i64>>(&mut budget(1))
    .unwrap_err();
    assert_eq!(error.path, vec![4, 1]);
    assert!(
        Potential::<Name>::from("{ flowNexus }")
            .actualize(&mut budget(4))
            .is_err()
    );
}

#[test]
fn a_named_single_field_keeps_its_struct_form() {
    let named: NamedField = Potential::from("{ flowNexus }")
        .actualize(&mut budget(2))
        .unwrap();
    assert_eq!(<NamedField as Compositional>::ARITY, 1);
    assert_eq!(
        named.datomize(Path::root()).protosize().textualize(),
        "{ flowNexus }"
    );
    assert!(
        Potential::<NamedField>::from("flowNexus")
            .actualize(&mut budget(2))
            .is_err()
    );
}
