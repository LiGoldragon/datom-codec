//! A map: sorted by key, each key once, written as a `⦃ ⦄` enclosure of headed
//! entries, the key's one word being the head of its value.

use std::collections::BTreeMap;

use datom_codec::{
    Actualizing, Branchable, Budget, Compositional, Datom, Datomizable, Error, ErrorKind,
    ErrorLayer, Form, FormVariant, Keying, Path, Potential, PotentialExtenting,
};
use protos::{
    Compactable, ExtentAccess, PositionAccess, Protosizable, ReaderBudget, Textualizable,
};

fn budget() -> Budget {
    Budget {
        remaining: 4_096,
        reader: ReaderBudget::try_from(4_096).unwrap(),
        depth: 0,
        maximum_depth: 4_096,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Compositional, Datomizable)]
struct LockName(String);
impl Keying for LockName {
    fn as_word(&self) -> &str {
        self.0.as_word()
    }
    fn from_word(word: &str) -> Self {
        Self(String::from_word(word))
    }
}

type Locks = BTreeMap<LockName, i64>;

fn read<T: datom_codec::Composing>(text: &str) -> Result<T, Error> {
    Potential::<T>::from(text).actualize(&mut budget())
}

fn locks() -> Locks {
    BTreeMap::from([
        (LockName("deploy".into()), 43),
        (LockName("build".into()), 42),
    ])
}

#[test]
fn the_visions_map_round_trips_as_a_newtype_keyed_map_to_integer() {
    let text = "⦃ build.42 deploy.43 ⦄";
    let map: Locks = read(text).unwrap();
    assert_eq!(map, locks());
    let protos = map.datomize(Path::root()).protosize();
    assert_eq!(protos.compact(), text);
    // Headed entries are elements with a next layer, so the canonical print
    // hangs them beneath the first, and reads back as the same map.
    let printed = protos.textualize();
    assert_eq!(printed, "⦃ build.42\n  deploy.43 ⦄");
    assert_eq!(read::<Locks>(&printed).unwrap(), locks());
}

#[test]
fn a_string_keyed_map_nests_in_a_struct_and_keeps_its_entries_in_key_order() {
    let map: BTreeMap<String, Vec<i64>> = read("⦃ zeta.[ 1 2 ] alpha.[] ⦄").unwrap();
    assert_eq!(
        map.keys().map(String::as_str).collect::<Vec<_>>(),
        ["alpha", "zeta"]
    );
    let text = map.datomize(Path::root()).protosize().compact();
    assert_eq!(text, "⦃ alpha.[] zeta.[ 1 2 ] ⦄");
    let pair: (i64, BTreeMap<String, Option<i64>>) = read("{ 7 ⦃ a.Some.1 b.None ⦄ }").unwrap();
    assert_eq!(pair.1["a"], Some(1));
    assert_eq!(pair.1["b"], None);
    assert_eq!(
        pair.datomize(Path::root()).protosize().compact(),
        "{ 7 ⦃ a.Some.1 b.None ⦄ }"
    );
}

#[test]
fn every_entry_sits_at_its_index_and_its_value_at_its_child_one() {
    let datom = locks().datomize(vec![2]);
    let Form::Map(entries) = &datom.form else {
        panic!("a map datomizes as Map");
    };
    assert_eq!(datom.path, vec![2]);
    for (index, entry) in entries.iter().enumerate() {
        assert_eq!(entry.path, vec![2, index as i64]);
        let Form::FormVariant(FormVariant { datom: value, .. }) = &entry.form else {
            panic!("an entry is a headed node");
        };
        assert_eq!(value.path, entry.path.child(1));
    }
}

#[test]
fn an_empty_map_is_the_empty_enclosure() {
    let empty = Locks::new();
    let text = empty.datomize(Path::root()).protosize().textualize();
    assert_eq!(text, "⦃⦄");
    assert_eq!(read::<Locks>(&text).unwrap(), empty);
    assert_eq!(read::<Locks>("⦃ ⦄").unwrap(), empty);
}

#[test]
fn a_key_read_twice_is_refused_naming_the_key() {
    let error = read::<Locks>("⦃ build.42 deploy.43 build.44 ⦄").unwrap_err();
    assert_eq!(error.layer, ErrorLayer::Composition);
    assert_eq!(error.path, vec![2]);
    assert_eq!(
        error.kind,
        ErrorKind::DuplicateKey {
            key: "build".into()
        }
    );
    let mut potential = Potential::<Locks>::from("⦃ build.42 build.44 ⦄");
    let error = potential.actualize(&mut budget()).unwrap_err();
    let extent = potential.reader_extent(&error.path).unwrap();
    assert_eq!(
        &"⦃ build.42 build.44 ⦄"[extent.start().get()..extent.end().get()],
        "build.44"
    );
    let datom = error.datomize(Path::root());
    let text = datom.protosize().textualize();
    assert!(text.contains("DuplicateKey.build"), "{text}");
    assert_eq!(read::<Error>(&text).unwrap(), error);
}

#[test]
fn a_value_with_a_separator_at_an_edge_stands_bare_after_its_key() {
    for value in [
        ".config", "Hello.", "::1", "a..b", "a!", "Some..x", "a.b.", "...",
    ] {
        let map = BTreeMap::from([("key".to_owned(), value.to_owned())]);
        let text = map.datomize(Path::root()).protosize().compact();
        assert_eq!(text, format!("⦃ key.{value} ⦄"));
        assert_eq!(read::<BTreeMap<String, String>>(&text), Ok(map), "{text}");
        let map = BTreeMap::from([("key".to_owned(), Some(value.to_owned()))]);
        let text = map.datomize(Path::root()).protosize().compact();
        assert_eq!(
            read::<BTreeMap<String, Option<String>>>(&text),
            Ok(map),
            "{text}"
        );
    }
    let text = "⦃ build.4..2 ⦄";
    let mut potential = Potential::<Locks>::from(text);
    let error = potential.actualize(&mut budget()).unwrap_err();
    let extent = potential.reader_extent(&error.path).unwrap();
    assert_eq!(
        &text[extent.start().get()..extent.end().get()],
        "build.4..2"
    );
    assert_eq!(error.path, vec![0, 1]);
    assert_eq!(
        error.kind,
        ErrorKind::Value {
            expected: "Integer".into(),
            value: "4..2".into()
        }
    );
    let error = read::<BTreeMap<String, String>>("⦃ key.«.config» ⦄").unwrap_err();
    assert_eq!((error.layer, error.path), (ErrorLayer::Datom, vec![0, 1]));
    for text in ["⦃ key. ⦄", "⦃ .key ⦄", "⦃ a:b..c ⦄"] {
        let error = read::<BTreeMap<String, String>>(text).unwrap_err();
        assert_eq!(
            error.kind,
            ErrorKind::Form {
                expected: "Variant".into(),
                found: "Bare".into()
            },
            "{text}"
        );
    }
}

#[test]
fn a_child_without_a_head_is_refused() {
    for (text, path, found) in [
        ("⦃ build.42 deploy ⦄", vec![1], "Bare"),
        ("⦃ 42 ⦄", vec![0], "Bare"),
        ("⦃ { build 42 } ⦄", vec![0], "Struct"),
        ("⦃ build!42 ⦄", vec![0], "Bare"),
    ] {
        let error = read::<Locks>(text).unwrap_err();
        assert_eq!(error.layer, ErrorLayer::Composition, "{text}");
        assert_eq!(error.path, path, "{text}");
        assert_eq!(
            error.kind,
            ErrorKind::Form {
                expected: "Variant".into(),
                found: found.into()
            },
            "{text}"
        );
    }
}

#[test]
fn a_key_that_is_not_one_word_is_refused_when_read() {
    for head in ["a b", "a:b", "a!b", "a.b", "a{b", ""] {
        let entry = Datom {
            path: vec![0],
            form: Form::FormVariant(FormVariant {
                symbol: protos::Symbol(head.into()),
                datom: Box::new(Datom {
                    path: vec![0, 1],
                    form: Form::Bare("1".into()),
                }),
            }),
        };
        let datom = Datom {
            path: Path::root(),
            form: Form::Map(vec![entry]),
        };
        let error = datom_codec::Composable::compose::<Locks>(&datom, &mut budget()).unwrap_err();
        assert_eq!(error.path, vec![0], "{head:?}");
        assert_eq!(
            error.kind,
            ErrorKind::Value {
                expected: "map key word".into(),
                value: head.into()
            },
            "{head:?}"
        );
    }
}

#[test]
fn the_enclosure_is_refused_where_a_map_is_not_expected() {
    for text in ["⦃ ⦄", "⦃ a.1 ⦄"] {
        let error = read::<Vec<i64>>(text).unwrap_err();
        assert_eq!(error.layer, ErrorLayer::Composition, "{text}");
        assert_eq!(error.path, Path::root(), "{text}");
        assert_eq!(
            error.kind,
            ErrorKind::Form {
                expected: "Vector".into(),
                found: "Map".into()
            },
            "{text}"
        );
        assert!(read::<String>(text).is_err(), "{text}");
    }
    let error = read::<Locks>("[ build.42 ]").unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Form {
            expected: "Map".into(),
            found: "Vector".into()
        }
    );
}

#[test]
fn a_bad_map_value_keeps_the_value_path_and_extent() {
    let text = "⦃ build.notInteger ⦄";
    let mut potential = Potential::<Locks>::from(text);
    let error = potential.actualize(&mut budget()).unwrap_err();
    assert_eq!(error.layer, ErrorLayer::Composition);
    assert_eq!(error.path, vec![0, 1]);
    assert_eq!(
        error.kind,
        ErrorKind::Value {
            expected: "Integer".into(),
            value: "notInteger".into(),
        }
    );
    let extent = potential.reader_extent(&error.path).unwrap();
    assert_eq!(
        &text[extent.start().get()..extent.end().get()],
        "notInteger"
    );
}
