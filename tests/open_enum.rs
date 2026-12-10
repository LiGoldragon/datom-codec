//! An open enum takes a variant added while the system runs. A fixed word
//! reads as its fixed variant and any other well-formed capitalized word as
//! the added arm; an added value is written exactly as a fixed one is; and the
//! words a Nexus keeps admit only what was fixed or added.

use datom_codec::{
    Actualizing, Branchable, Budget, Composing, Compositional, Datomizable, ErrorKind, OpenEnum,
    OpenEnumAdded, OpenEnumAdding, OpenEnumRefusal, OpenEnumRegistering, OpenEnumVariants, Path,
    Potential, VariantName,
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
fn a_fixed_word_names_its_fixed_variant_and_any_other_the_added_arm() {
    assert_eq!(Domain::named("System", ()), Ok(Domain::System));
    assert_eq!(
        Role::named("Design", Domain::System),
        Ok(Role::Design(Domain::System))
    );
    let commit = domain("Commit");
    assert!(matches!(commit, Domain::Added(_)));
    assert_eq!(commit.variant_name(), "Commit");
    let role = Role::named("Operation", commit.clone()).unwrap();
    assert_eq!(role, Role::Operation(commit.clone()));
    let research = Role::named("Research", domain("EthosOne")).unwrap();
    assert!(matches!(research, Role::Added(_)));
    assert_eq!(research.variant_name(), "Research");
    assert_eq!(research.carried(), &domain("EthosOne"));
    assert_eq!(
        Role::FIXED,
        ["Direction", "Design", "Code", "Audit", "Operation"]
    );
    assert_eq!(Domain::FIXED, ["System"]);
    assert!(Lone::FIXED.is_empty());
    assert_eq!(Lone::named("Only", ()).unwrap().variant_name(), "Only");
}

#[test]
fn a_word_is_an_ascii_capital_then_ascii_letters_and_digits() {
    assert_eq!(Domain::named("", ()), Err(OpenEnumRefusal::Empty));
    assert_eq!(
        Domain::named("system", ()),
        Err(OpenEnumRefusal::InitialNotCapital("system".to_owned()))
    );
    assert_eq!(
        Domain::named("Ethos.One", ()),
        Err(OpenEnumRefusal::NotLetterOrDigit("Ethos.One".to_owned()))
    );
    assert_eq!(
        Domain::named("Ethos One", ()),
        Err(OpenEnumRefusal::NotLetterOrDigit("Ethos One".to_owned()))
    );
    assert!(Domain::named("CriomOS", ()).is_ok());
    assert!(Domain::named("Nexus1", ()).is_ok());
    assert_eq!(
        "Écrit".parse::<VariantName>(),
        Err(OpenEnumRefusal::InitialNotCapital("Écrit".to_owned()))
    );
    assert_eq!(
        "CriomOS".parse::<VariantName>().unwrap().to_string(),
        "CriomOS"
    );
}

#[test]
fn a_fixed_word_is_never_made_as_an_added_one() {
    assert_eq!(
        <OpenEnumAdded<Domain, ()> as OpenEnumAdding<Domain, ()>>::adding("System", ()),
        Err(OpenEnumRefusal::Fixed("System".to_owned()))
    );
    assert_eq!(
        <OpenEnumAdded<Role, Domain> as OpenEnumAdding<Role, Domain>>::adding(
            "Design",
            Domain::System
        ),
        Err(OpenEnumRefusal::Fixed("Design".to_owned()))
    );
    let added = <OpenEnumAdded<Role, Domain> as OpenEnumAdding<Role, Domain>>::adding(
        "Review",
        Domain::System,
    )
    .unwrap();
    assert_eq!(added.variant_name().as_ref(), "Review");
    assert_eq!(added.carried(), &Domain::System);
}

#[test]
fn an_added_value_is_written_and_read_as_a_fixed_one_is() {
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
                role: Role::named("Operation", domain("Commit")).unwrap(),
                domain: domain("Commit"),
            },
            "{ Operation.Commit\n  Commit }",
        ),
        (
            Faculty {
                role: Role::named("Research", domain("EthosOne")).unwrap(),
                domain: domain("CriomOS"),
            },
            "{ Research.EthosOne\n  CriomOS }",
        ),
    ] {
        assert_eq!(value.text(), text);
        assert_eq!(Faculty::read(text).unwrap(), value);
        assert_eq!(Faculty::read(&text.replace("\n  ", " ")).unwrap(), value);
    }
    assert_eq!(Domain::read("System").unwrap(), Domain::System);
    assert_eq!(Domain::read("Commit").unwrap(), domain("Commit"));
}

#[test]
fn reading_checks_the_form_of_a_word_alone() {
    let error = Domain::read("commit").unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Variant {
            expected: "Domain".to_owned(),
            found: "commit".to_owned(),
        }
    );
    let error = Role::read("review.System").unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Variant {
            expected: "Role".to_owned(),
            found: "review".to_owned(),
        }
    );
    let error = Domain::read("Operation.System").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Form { .. }), "{error:?}");
    let error = Role::read("Design").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Form { .. }), "{error:?}");
    let error = Role::read("Design.system").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Variant { .. }), "{error:?}");
}

#[test]
fn a_variant_name_is_written_bare_and_read_checked() {
    let name: VariantName = "EthosOne".parse().unwrap();
    assert_eq!(name.text(), "EthosOne");
    assert_eq!(VariantName::read("EthosOne").unwrap(), name);
    let error = VariantName::read("ethosOne").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Value { .. }), "{error:?}");
    let error = VariantName::read("{ EthosOne }").unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Form { .. }), "{error:?}");
}

#[test]
fn the_kept_words_admit_only_what_is_fixed_or_added() {
    let mut domains = OpenEnumVariants::<Domain>::default();
    assert!(domains.holds("System"));
    assert!(!domains.holds("Commit"));
    assert_eq!(domains.admits(&Domain::System), Ok(()));
    assert_eq!(
        domains.admits(&domain("Commit")),
        Err(OpenEnumRefusal::NeverAdded("Commit".to_owned()))
    );
    assert_eq!(domains.add("Commit"), Ok(()));
    assert_eq!(domains.admits(&domain("Commit")), Ok(()));
    assert_eq!(
        domains.add("Commit"),
        Err(OpenEnumRefusal::AlreadyAdded("Commit".to_owned()))
    );
    assert_eq!(
        domains.add("System"),
        Err(OpenEnumRefusal::Fixed("System".to_owned()))
    );
    assert_eq!(
        domains.add("commit"),
        Err(OpenEnumRefusal::InitialNotCapital("commit".to_owned()))
    );
    assert_eq!(domains.add("EthosOne"), Ok(()));
    let added: Vec<&str> = domains.added().iter().map(AsRef::as_ref).collect();
    assert_eq!(added, ["Commit", "EthosOne"]);

    let roles = OpenEnumVariants::<Role>::default();
    let research = Role::named("Research", Domain::System).unwrap();
    assert_eq!(
        roles.admits(&research),
        Err(OpenEnumRefusal::NeverAdded("Research".to_owned()))
    );
    assert_eq!(
        roles.admits(&Role::Design(domain("Unadded"))),
        Ok(()),
        "a role's own word is looked at, not what it carries"
    );
}
