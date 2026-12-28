//! Under the `rkyv` feature an open enum and the words a Nexus keeps for it
//! archive and restore equal. A word is checked where text is read
//! (`tests/open_enum.rs`); an archive gives back a stored word as it is.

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

/// A Role's archived layout, whose added word is any string.
#[derive(rkyv::Archive, rkyv::Serialize)]
enum ForgedRole {
    Direction(ForgedDomain),
    Design(ForgedDomain),
    Code(ForgedDomain),
    Audit(ForgedDomain),
    Operation(ForgedDomain),
    Added(ForgedCarriedAdded),
}

#[derive(rkyv::Archive, rkyv::Serialize)]
struct ForgedCarriedAdded {
    variant_name: String,
    carried: ForgedDomain,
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
    let commit = Domain::named("commit", ()).unwrap();
    for role in [
        Role::Design(Domain::System),
        Role::Operation(commit.clone()),
    ] {
        assert_eq!(crossed!(&role, Role), role);
    }
    assert_eq!(crossed!(&commit, Domain), commit);
    let mut domains = OpenEnumVariants::<Domain>::default();
    domains.add("commit").unwrap();
    domains.add("logosOne").unwrap();
    assert_eq!(crossed!(&domains, OpenEnumVariants<Domain>), domains);
}

#[test]
fn an_added_word_and_a_forged_one_archive_alike() {
    let added =
        rkyv::to_bytes::<rkyv::rancor::Error>(&Domain::named("commit", ()).unwrap()).unwrap();
    let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedDomain::Added(ForgedAdded {
        variant_name: "commit".to_owned(),
        carried: (),
    }))
    .unwrap();
    assert_eq!(added.as_slice(), forged.as_slice());
    let fixed = rkyv::to_bytes::<rkyv::rancor::Error>(&Domain::System).unwrap();
    let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedDomain::System).unwrap();
    assert_eq!(fixed.as_slice(), forged.as_slice());
    for (fixed, forged) in [
        (
            Role::Direction(Domain::System),
            ForgedRole::Direction(ForgedDomain::System),
        ),
        (
            Role::Design(Domain::System),
            ForgedRole::Design(ForgedDomain::System),
        ),
        (
            Role::Code(Domain::System),
            ForgedRole::Code(ForgedDomain::System),
        ),
        (
            Role::Audit(Domain::System),
            ForgedRole::Audit(ForgedDomain::System),
        ),
        (
            Role::Operation(Domain::System),
            ForgedRole::Operation(ForgedDomain::System),
        ),
    ] {
        let fixed = rkyv::to_bytes::<rkyv::rancor::Error>(&fixed).unwrap();
        let forged = rkyv::to_bytes::<rkyv::rancor::Error>(&forged).unwrap();
        assert_eq!(fixed.as_slice(), forged.as_slice());
    }
}

#[test]
fn an_archive_gives_back_a_stored_word_as_it_is() {
    for word in ["commit", "Commit", "System", "logos.one", "1commit", ""] {
        let stored = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedDomain::Added(ForgedAdded {
            variant_name: word.to_owned(),
            carried: (),
        }))
        .unwrap();
        let domain = rkyv::from_bytes::<Domain, rkyv::rancor::Error>(&stored).unwrap();
        assert!(matches!(domain, Domain::Added(_)), "{word:?}");
        assert_eq!(domain.variant_name(), word);

        let stored =
            rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedRole::Added(ForgedCarriedAdded {
                variant_name: word.to_owned(),
                carried: ForgedDomain::System,
            }))
            .unwrap();
        let role = rkyv::from_bytes::<Role, rkyv::rancor::Error>(&stored).unwrap();
        assert_eq!(role.variant_name(), word);
        assert_eq!(role.carried(), &Domain::System);
    }
    let words = ["commit", "Commit", "commit"];
    let stored = rkyv::to_bytes::<rkyv::rancor::Error>(&ForgedVariants {
        added: words.map(str::to_owned).to_vec(),
    })
    .unwrap();
    let kept = rkyv::from_bytes::<OpenEnumVariants<Domain>, rkyv::rancor::Error>(&stored).unwrap();
    assert_eq!(
        kept.added()
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>(),
        words
    );
    assert_eq!(kept.admits(&Domain::named("commit", ()).unwrap()), Ok(()));
    assert_eq!(
        kept.admits(&Domain::named("other", ()).unwrap()),
        Err(OpenEnumRefusal::NeverAdded("other".to_owned()))
    );
}
