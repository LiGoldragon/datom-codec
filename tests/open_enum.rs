//! An open enum takes a variant added while the system runs. A capitalized
//! word is a fixed variant, and an uncapitalized word is a minted camel ID,
//! written bare and read back as the added arm; a capitalized word that is not
//! fixed is refused when read. An open enum whose variants carry a type mints
//! no word yet, and still writes and reads its fixed variants. The words a
//! Nexus keeps admit only what was fixed or added.

use datom_codec::{
    Actualizing, Branchable, Budget, CamelId, Composing, Compositional, Datomizable, ErrorKind,
    OpenEnum, OpenEnumAdded, OpenEnumAdding, OpenEnumMinting, OpenEnumRefusal, OpenEnumRegistering,
    OpenEnumVariants, Path, Potential,
};
use protos::{Protosizable, ReaderBudget, Textualizable};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Compositional, Datomizable, OpenEnum)]
enum Domain {
    System,
    Added(OpenEnumAdded<Domain, ()>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Compositional, Datomizable, OpenEnum)]
enum Role {
    Direction(Domain),
    Design(Domain),
    Code(Domain),
    Audit(Domain),
    Operation(Domain),
    Added(OpenEnumAdded<Role, Domain>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Compositional, Datomizable, OpenEnum)]
enum Lone {
    Added(OpenEnumAdded<Lone, ()>),
}

#[derive(Clone, Debug, PartialEq, Compositional, Datomizable)]
struct Faculty {
    role: Role,
    domain: Domain,
}

fn budget() -> Budget {
    Budget {
        remaining: 4_096,
        reader: ReaderBudget::try_from(4_096).unwrap(),
        depth: 0,
        maximum_depth: 4_096,
    }
}

trait Texting: Sized {
    fn text(&self) -> String;
    fn read(text: &str) -> Result<Self, datom_codec::Error>;
}

impl<T: Datomizable + Composing> Texting for T {
    fn text(&self) -> String {
        self.datomize(Path::root()).protosize().textualize()
    }
    fn read(text: &str) -> Result<Self, datom_codec::Error> {
        Potential::<T>::from(text.to_owned()).actualize(&mut budget())
    }
}

fn domain(word: &str) -> Domain {
    Domain::named(word, ()).unwrap()
}

#[test]
fn a_fixed_word_names_its_fixed_variant_and_a_camel_id_the_added_arm() {
    assert_eq!(Domain::named("System", ()), Ok(Domain::System));
    assert_eq!(
        Role::named("Design", Domain::System),
        Ok(Role::Design(Domain::System))
    );
    let commit = domain("commit");
    assert!(matches!(commit, Domain::Added(_)));
    assert_eq!(commit.variant_name(), "commit");
    let role = Role::named("Operation", commit.clone()).unwrap();
    assert_eq!(role, Role::Operation(commit.clone()));
    assert_eq!(
        Role::FIXED,
        ["Direction", "Design", "Code", "Audit", "Operation"]
    );
    assert_eq!(Domain::FIXED, ["System"]);
    assert!(Lone::FIXED.is_empty());
    assert_eq!(Lone::named("only", ()).unwrap().variant_name(), "only");
    assert_eq!(Domain::MINTING, OpenEnumMinting::Bare);
    assert_eq!(Role::MINTING, OpenEnumMinting::Unformed);
}

#[test]
fn a_minted_word_is_an_ascii_lowercase_then_ascii_letters_and_digits() {
    assert_eq!(Domain::named("", ()), Err(OpenEnumRefusal::Empty));
    assert_eq!(
        Domain::named("Commit", ()),
        Err(OpenEnumRefusal::InitialNotLowercase("Commit".to_owned()))
    );
    assert_eq!(
        Domain::named("1commit", ()),
        Err(OpenEnumRefusal::InitialNotLowercase("1commit".to_owned()))
    );
    assert_eq!(
        Domain::named("ethos.one", ()),
        Err(OpenEnumRefusal::NotLetterOrDigit("ethos.one".to_owned()))
    );
    assert_eq!(
        Domain::named("ethos one", ()),
        Err(OpenEnumRefusal::NotLetterOrDigit("ethos one".to_owned()))
    );
    assert_eq!(
        Domain::named("ethos_one", ()),
        Err(OpenEnumRefusal::NotLetterOrDigit("ethos_one".to_owned()))
    );
    assert!(Domain::named("criomOS2", ()).is_ok());
    assert!(Domain::named("weaving", ()).is_ok());
    assert_eq!(
        "écrit".parse::<CamelId>(),
        Err(OpenEnumRefusal::InitialNotLowercase("écrit".to_owned()))
    );
    assert_eq!(
        "criomOS2".parse::<CamelId>().unwrap().to_string(),
        "criomOS2"
    );
}

#[test]
fn a_capitalized_word_is_never_made_as_an_added_one() {
    assert_eq!(
        <OpenEnumAdded<Domain, ()> as OpenEnumAdding<Domain, ()>>::adding("System", ()),
        Err(OpenEnumRefusal::InitialNotLowercase("System".to_owned()))
    );
    let added =
        <OpenEnumAdded<Domain, ()> as OpenEnumAdding<Domain, ()>>::adding("review", ()).unwrap();
    assert_eq!(added.variant_name().as_ref(), "review");
    assert_eq!(added.carried(), &());
}

#[test]
fn a_minted_word_of_an_open_enum_carrying_a_type_has_no_form_yet() {
    assert_eq!(
        Role::named("review", Domain::System),
        Err(OpenEnumRefusal::CarriedMintHasNoForm("review".to_owned()))
    );
    assert_eq!(
        <OpenEnumAdded<Role, Domain> as OpenEnumAdding<Role, Domain>>::adding(
            "review",
            Domain::System
        ),
        Err(OpenEnumRefusal::CarriedMintHasNoForm("review".to_owned()))
    );
    let mut roles = OpenEnumVariants::<Role>::default();
    assert_eq!(
        roles.add("review"),
        Err(OpenEnumRefusal::CarriedMintHasNoForm("review".to_owned()))
    );
    assert!(roles.added().is_empty());
}

#[test]
fn a_minted_word_is_written_bare_and_a_fixed_one_as_a_variant_is() {
    for (value, text) in [
        (
            Faculty {
                role: Role::Design(Domain::System),
                domain: Domain::System,
            },
            "{ Design.System\n  System }",
        ),
        (
            Faculty {
                role: Role::Operation(domain("commit")),
                domain: domain("commit"),
            },
            "{ Operation.commit\n  commit }",
        ),
        (
            Faculty {
                role: Role::Code(domain("ethosOne")),
                domain: domain("criomOS2"),
            },
            "{ Code.ethosOne\n  criomOS2 }",
        ),
    ] {
        assert_eq!(value.text(), text);
        assert_eq!(Faculty::read(text).unwrap(), value);
        assert_eq!(Faculty::read(&text.replace("\n  ", " ")).unwrap(), value);
    }
    assert_eq!(Domain::read("System").unwrap(), Domain::System);
    assert_eq!(Domain::read("commit").unwrap(), domain("commit"));
    assert_eq!(domain("weaving").text(), "weaving");
    assert_eq!(
        Lone::read("only").unwrap(),
        Lone::named("only", ()).unwrap()
    );
}

#[test]
fn reading_refuses_a_capitalized_word_that_is_not_fixed() {
    let error = Domain::read("Commit").unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Variant {
            expected: "Domain".to_owned(),
            found: "Commit".to_owned(),
        }
    );
    let error = Role::read("Review.System").unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Variant {
            expected: "Role".to_owned(),
            found: "Review".to_owned(),
        }
    );
    let error = Lone::read("Only").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Variant { .. }), "{error:?}");
    let error = Domain::read("Operation.System").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Form { .. }), "{error:?}");
    let error = Role::read("Design").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Form { .. }), "{error:?}");
    let error = Role::read("Design.Commit").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Variant { .. }), "{error:?}");
}

#[test]
fn reading_an_open_enum_carrying_a_type_refuses_a_minted_word() {
    let error = Role::read("review.System").unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Variant {
            expected: "Role".to_owned(),
            found: "review".to_owned(),
        }
    );
    assert_eq!(
        Role::read("Design.System").unwrap(),
        Role::Design(Domain::System)
    );
    assert_eq!(
        Role::read("Design.commit").unwrap(),
        Role::Design(domain("commit"))
    );
}

#[test]
fn a_camel_id_is_written_bare_and_read_checked() {
    let name: CamelId = "ethosOne".parse().unwrap();
    assert_eq!(name.text(), "ethosOne");
    assert_eq!(CamelId::read("ethosOne").unwrap(), name);
    let error = CamelId::read("EthosOne").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Value { .. }), "{error:?}");
    let error = CamelId::read("{ ethosOne }").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Form { .. }), "{error:?}");
}

#[test]
fn the_kept_words_admit_only_what_is_fixed_or_added() {
    let mut domains = OpenEnumVariants::<Domain>::default();
    assert!(domains.holds("System"));
    assert!(!domains.holds("commit"));
    assert_eq!(domains.admits(&Domain::System), Ok(()));
    assert_eq!(
        domains.admits(&domain("commit")),
        Err(OpenEnumRefusal::NeverAdded("commit".to_owned()))
    );
    assert_eq!(domains.add("commit"), Ok(()));
    assert_eq!(domains.admits(&domain("commit")), Ok(()));
    assert_eq!(
        domains.add("commit"),
        Err(OpenEnumRefusal::AlreadyAdded("commit".to_owned()))
    );
    assert_eq!(
        domains.add("System"),
        Err(OpenEnumRefusal::InitialNotLowercase("System".to_owned()))
    );
    assert_eq!(
        domains.add("Commit"),
        Err(OpenEnumRefusal::InitialNotLowercase("Commit".to_owned()))
    );
    assert_eq!(domains.add("ethosOne"), Ok(()));
    let added: Vec<&str> = domains.added().iter().map(AsRef::as_ref).collect();
    assert_eq!(added, ["commit", "ethosOne"]);

    let roles = OpenEnumVariants::<Role>::default();
    assert_eq!(
        roles.admits(&Role::Design(domain("unadded"))),
        Ok(()),
        "a role's own word is looked at, not what it carries"
    );
}
