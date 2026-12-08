//! Under the `rkyv` feature an open enum and the words a Nexus keeps for it
//! archive and restore equal, and reading an archive checks again what making
//! a value checks: a well-formed word, never a fixed word as an added one, and
//! no word kept twice.

use datom_codec::{
    OpenEnum, OpenEnumAdded, OpenEnumRefusal, OpenEnumRegistering, OpenEnumVariants,
};

#[derive(
    Clone, Debug, PartialEq, Eq, Hash, OpenEnum, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
enum Domain {
    System,
    Added(OpenEnumAdded<Domain, ()>),
}

#[derive(
    Clone, Debug, PartialEq, Eq, Hash, OpenEnum, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
enum Role {
    Direction(Domain),
    Design(Domain),
    Code(Domain),
    Audit(Domain),
    Operation(Domain),
    Added(OpenEnumAdded<Role, Domain>),
}

/// A Domain's archived layout, whose added word is any string.
#[derive(rkyv::Archive, rkyv::Serialize)]
enum ForgedDomain {
    System,
    Added(ForgedAdded),
}

#[derive(rkyv::Archive, rkyv::Serialize)]
struct ForgedAdded {
    variant_name: String,
    carried: (),
}

/// The kept words' archived layout, holding any strings.
#[derive(rkyv::Archive, rkyv::Serialize)]
struct ForgedVariants {
    added: Vec<String>,
}

/// A value archived and restored.
macro_rules! crossed {
    ($value:expr, $type:ty) => {{
        let bytes = rkyv::to_bytes::<rkyv::rancor::Error>($value).expect("archives");
        rkyv::from_bytes::<$type, rkyv::rancor::Error>(&bytes).expect("restores")
    }};
}

#[test]
fn an_open_enum_archives_and_restores_equal() {
    let commit = Domain::named("Commit", ()).unwrap();
    for role in [
        Role::Design(Domain::System),
        Role::Operation(commit.clone()),
        Role::named("Research", commit.clone()).unwrap(),
    ] {
        assert_eq!(crossed!(&role, Role), role);
    }
    assert_eq!(crossed!(&commit, Domain), commit);
    let mut domains = OpenEnumVariants::<Domain>::default();
    domains.add("Commit").unwrap();
    domains.add("EthosOne").unwrap();
    assert_eq!(crossed!(&domains, OpenEnumVariants<Domain>), domains);
}

#[test]
fn an_added_word_and_a_forged_one_archive_alike() {
    let added =
        rkyv::to_bytes::<rkyv::rancor::Error>(&Domain::named("Commit", ()).unwrap()).unwrap();
    let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedDomain::Added(ForgedAdded {
        variant_name: "Commit".to_owned(),
        carried: (),
    }))
    .unwrap();
    assert_eq!(added.as_slice(), forged.as_slice());
    let fixed = rkyv::to_bytes::<rkyv::rancor::Error>(&Domain::System).unwrap();
    let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedDomain::System).unwrap();
    assert_eq!(fixed.as_slice(), forged.as_slice());
}

#[test]
fn reading_an_archive_refuses_a_fixed_word_as_an_added_one() {
    let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedDomain::Added(ForgedAdded {
        variant_name: "System".to_owned(),
        carried: (),
    }))
    .unwrap();
    assert!(rkyv::from_bytes::<Domain, rkyv::rancor::Error>(&forged).is_err());
    let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedDomain::Added(ForgedAdded {
        variant_name: "commit".to_owned(),
        carried: (),
    }))
    .unwrap();
    assert!(rkyv::from_bytes::<Domain, rkyv::rancor::Error>(&forged).is_err());
}

#[test]
fn reading_kept_words_refuses_a_fixed_a_malformed_or_a_twice_kept_word() {
    for words in [
        vec!["System".to_owned()],
        vec!["commit".to_owned()],
        vec!["Commit".to_owned(), "Commit".to_owned()],
    ] {
        let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedVariants {
            added: words.clone(),
        })
        .unwrap();
        assert!(
            rkyv::from_bytes::<OpenEnumVariants<Domain>, rkyv::rancor::Error>(&forged).is_err(),
            "{words:?}"
        );
    }
    let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedVariants {
        added: vec!["Commit".to_owned()],
    })
    .unwrap();
    let restored =
        rkyv::from_bytes::<OpenEnumVariants<Domain>, rkyv::rancor::Error>(&forged).unwrap();
    assert_eq!(
        restored.admits(&Domain::named("Commit", ()).unwrap()),
        Ok(())
    );
    assert_eq!(
        restored.admits(&Domain::named("Other", ()).unwrap()),
        Err(OpenEnumRefusal::NeverAdded("Other".to_owned()))
    );
}
