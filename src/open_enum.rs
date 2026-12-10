//! Open enums: an enum that takes a variant added while the system runs.
//!
//! An open enum keeps its fixed variants as Rust variants and holds every
//! other word in one added arm, an [`OpenEnumAdded`]. Every variant carries
//! the same one type, or nothing, and an added word carries it too. An added
//! value is written exactly as a fixed one is, a bare word or a headed
//! variant, and a fixed word always reads as its fixed variant, so a value has
//! one spelling and one identity.
//!
//! Reading checks the word's form alone. Whether a word was ever added is
//! asked of the words a Nexus keeps for the enum, its [`OpenEnumVariants`].
//! The `OpenEnum` derive gives an enum its [`OpenEnum`] behaviour, and the
//! `Datomizable` and `Compositional` derives write and read it as a variant.

use std::{fmt, marker::PhantomData, str::FromStr};

use crate::{
    Budget, Budgeted, Composing, Datom, Datomizable, Error, ErrorKind, ErrorRaising, Form, Naming,
    Path,
};

/// A variant's word: an ASCII capital, then ASCII letters and digits
/// (`System`, `CriomOS`, `EthosOne`). It is made only by checking a word.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize))]
pub struct VariantName(String);

/// Why a word is not a variant of an open enum, or not added to it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "rkyv",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
pub enum OpenEnumRefusal {
    /// The word is empty.
    Empty,
    /// The word does not begin with an ASCII capital.
    InitialNotCapital(String),
    /// The word holds more than ASCII letters and digits.
    NotLetterOrDigit(String),
    /// The word is a fixed variant's, which is never added.
    Fixed(String),
    /// The word was added before.
    AlreadyAdded(String),
    /// The value's word was never added.
    NeverAdded(String),
}

/// An enum whose fixed variants are Rust variants and whose other words are
/// added while the system runs. The `OpenEnum` derive bears it.
pub trait OpenEnum: Sized {
    /// What every variant carries, the added ones too: the one type, or `()`.
    type Carried;
    /// The fixed variants' words, in their order.
    const FIXED: &'static [&'static str];
    /// The value a word names, carrying `carried`: a fixed word is its fixed
    /// variant, and any other well-formed word an added one.
    fn named(word: &str, carried: Self::Carried) -> Result<Self, OpenEnumRefusal>;
    /// The word the value is a variant by.
    fn variant_name(&self) -> &str;
    /// What the value carries.
    fn carried(&self) -> &Self::Carried;
}

/// The added arm of the open enum `E`: a word that is never one of `E`'s fixed
/// variants, and what it carries. Its fields are private, so it is made only
/// through [`OpenEnumAdding::adding`], which refuses a fixed word.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize))]
pub struct OpenEnumAdded<E, C> {
    variant_name: VariantName,
    carried: C,
    of: PhantomData<E>,
}

/// The making and reading of an open enum's added arm.
pub trait OpenEnumAdding<E, C>: Sized {
    /// The added arm of `E` for a word, carrying `carried`; a word that is
    /// not well formed, or is one of `E`'s fixed variants, is refused.
    fn adding(word: &str, carried: C) -> Result<Self, OpenEnumRefusal>;
    /// The added word.
    fn variant_name(&self) -> &VariantName;
    /// What the added word carries.
    fn carried(&self) -> &C;
}

/// The words added to one open enum while a Nexus runs, in the order they
/// were added: plain data a Nexus keeps in its Matrix.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize))]
pub struct OpenEnumVariants<E> {
    added: Vec<VariantName>,
    of: PhantomData<E>,
}

/// What a Nexus asks of the words it added to one open enum.
pub trait OpenEnumRegistering<E> {
    /// The words added, in the order they were added.
    fn added(&self) -> &[VariantName];
    /// Whether the word is a fixed variant's or was added.
    fn holds(&self, word: &str) -> bool;
    /// Adds a word, refusing one that is not well formed, a fixed variant's,
    /// or added before.
    fn add(&mut self, word: &str) -> Result<(), OpenEnumRefusal>;
    /// Whether the value's own word is fixed or added; what it carries is not
    /// looked at.
    fn admits(&self, value: &E) -> Result<(), OpenEnumRefusal>;
}

/// The check of a variant's word.
trait VariantWording {
    fn worded(&self) -> Result<(), OpenEnumRefusal>;
}

impl VariantWording for str {
    fn worded(&self) -> Result<(), OpenEnumRefusal> {
        let mut glyphs = self.chars();
        match glyphs.next() {
            None => Err(OpenEnumRefusal::Empty),
            Some(initial) if !initial.is_ascii_uppercase() => {
                Err(OpenEnumRefusal::InitialNotCapital(self.to_owned()))
            }
            Some(_) if !glyphs.all(|glyph| glyph.is_ascii_alphanumeric()) => {
                Err(OpenEnumRefusal::NotLetterOrDigit(self.to_owned()))
            }
            Some(_) => Ok(()),
        }
    }
}

impl FromStr for VariantName {
    type Err = OpenEnumRefusal;

    fn from_str(word: &str) -> Result<Self, OpenEnumRefusal> {
        word.worded()?;
        Ok(Self(word.to_owned()))
    }
}

impl TryFrom<String> for VariantName {
    type Error = OpenEnumRefusal;

    fn try_from(word: String) -> Result<Self, OpenEnumRefusal> {
        word.worded()?;
        Ok(Self(word))
    }
}

impl AsRef<str> for VariantName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VariantName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A variant's word is written bare.
impl Datomizable for VariantName {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at,
            form: Form::Bare(self.0.clone()),
        }
    }
}

/// A variant's word is read from a bare word, and its form is checked.
impl Composing for VariantName {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        let Form::Bare(word) = &datom.form else {
            return Err(Error::composition(
                datom.path.clone(),
                ErrorKind::Form {
                    expected: "Bare".to_owned(),
                    found: datom.form.form_name().to_owned(),
                },
            ));
        };
        word.parse().map_err(|_| {
            Error::composition(
                datom.path.clone(),
                ErrorKind::Value {
                    expected: "VariantName".to_owned(),
                    value: word.clone(),
                },
            )
        })
    }
}

impl fmt::Display for OpenEnumRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("a variant's word is empty"),
            Self::InitialNotCapital(word) => {
                write!(formatter, "{word:?} does not begin with an ASCII capital")
            }
            Self::NotLetterOrDigit(word) => {
                write!(
                    formatter,
                    "{word:?} holds more than ASCII letters and digits"
                )
            }
            Self::Fixed(word) => write!(formatter, "{word:?} is a fixed variant's word"),
            Self::AlreadyAdded(word) => write!(formatter, "{word:?} was added before"),
            Self::NeverAdded(word) => write!(formatter, "{word:?} was never added"),
        }
    }
}

impl std::error::Error for OpenEnumRefusal {}

impl<E: OpenEnum<Carried = C>, C> OpenEnumAdding<E, C> for OpenEnumAdded<E, C> {
    fn adding(word: &str, carried: C) -> Result<Self, OpenEnumRefusal> {
        let variant_name = word.parse()?;
        if E::FIXED.contains(&word) {
            return Err(OpenEnumRefusal::Fixed(word.to_owned()));
        }
        Ok(Self {
            variant_name,
            carried,
            of: PhantomData,
        })
    }

    fn variant_name(&self) -> &VariantName {
        &self.variant_name
    }

    fn carried(&self) -> &C {
        &self.carried
    }
}

impl<E> Default for OpenEnumVariants<E> {
    fn default() -> Self {
        Self {
            added: Vec::new(),
            of: PhantomData,
        }
    }
}

impl<E: OpenEnum> OpenEnumRegistering<E> for OpenEnumVariants<E> {
    fn added(&self) -> &[VariantName] {
        &self.added
    }

    fn holds(&self, word: &str) -> bool {
        E::FIXED.contains(&word) || self.added.iter().any(|added| added.0 == word)
    }

    fn add(&mut self, word: &str) -> Result<(), OpenEnumRefusal> {
        let variant_name = word.parse()?;
        if E::FIXED.contains(&word) {
            return Err(OpenEnumRefusal::Fixed(word.to_owned()));
        }
        if self.holds(word) {
            return Err(OpenEnumRefusal::AlreadyAdded(word.to_owned()));
        }
        self.added.push(variant_name);
        Ok(())
    }

    fn admits(&self, value: &E) -> Result<(), OpenEnumRefusal> {
        let word = value.variant_name();
        if self.holds(word) {
            Ok(())
        } else {
            Err(OpenEnumRefusal::NeverAdded(word.to_owned()))
        }
    }
}

/// Reading an archived word checks its form again.
#[cfg(feature = "rkyv")]
impl<D> rkyv::Deserialize<VariantName, D> for ArchivedVariantName
where
    D: rkyv::rancor::Fallible + ?Sized,
    D::Error: rkyv::rancor::Source,
{
    fn deserialize(&self, _deserializer: &mut D) -> Result<VariantName, D::Error> {
        self.0
            .as_str()
            .parse()
            .map_err(<D::Error as rkyv::rancor::Source>::new)
    }
}

/// Reading an archived added arm checks again that its word is well formed
/// and is none of the enum's fixed variants.
#[cfg(feature = "rkyv")]
impl<E, C, D> rkyv::Deserialize<OpenEnumAdded<E, C>, D> for ArchivedOpenEnumAdded<E, C>
where
    E: OpenEnum<Carried = C>,
    C: rkyv::Archive,
    C::Archived: rkyv::Deserialize<C, D>,
    D: rkyv::rancor::Fallible + ?Sized,
    D::Error: rkyv::rancor::Source,
{
    fn deserialize(&self, deserializer: &mut D) -> Result<OpenEnumAdded<E, C>, D::Error> {
        let variant_name: VariantName =
            rkyv::Deserialize::deserialize(&self.variant_name, deserializer)?;
        let carried: C = rkyv::Deserialize::deserialize(&self.carried, deserializer)?;
        <OpenEnumAdded<E, C> as OpenEnumAdding<E, C>>::adding(variant_name.as_ref(), carried)
            .map_err(<D::Error as rkyv::rancor::Source>::new)
    }
}

/// Reading archived added words adds each again, so a word that is not well
/// formed, a fixed variant's, or added twice is refused.
#[cfg(feature = "rkyv")]
impl<E, D> rkyv::Deserialize<OpenEnumVariants<E>, D> for ArchivedOpenEnumVariants<E>
where
    E: OpenEnum,
    D: rkyv::rancor::Fallible + ?Sized,
    D::Error: rkyv::rancor::Source,
{
    fn deserialize(&self, deserializer: &mut D) -> Result<OpenEnumVariants<E>, D::Error> {
        let mut variants = OpenEnumVariants::default();
        for archived in self.added.iter() {
            let word: VariantName = rkyv::Deserialize::deserialize(archived, deserializer)?;
            variants
                .add(word.as_ref())
                .map_err(<D::Error as rkyv::rancor::Source>::new)?;
        }
        Ok(variants)
    }
}
