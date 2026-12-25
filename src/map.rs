//! A map is written as a `⦃ ⦄` enclosure whose every entry is a headed node:
//! the key's one word, then the value. Entries are written in key order, and a
//! key is held at most once.

use std::collections::{BTreeMap, btree_map::Entry};

use crate::composition::BareStringSyntax;
use crate::*;

/// A type that may key a map, and its one word: the word is the head of the
/// key's entry, written as it is and read back. A newtype over `String`
/// delegates both to its string. Like any datom ascent, writing a key does not
/// check it.
pub trait Keying: Ord + Sized {
    fn as_word(&self) -> &str;
    fn from_word(word: &str) -> Self;
}

impl Keying for String {
    fn as_word(&self) -> &str {
        self
    }
    fn from_word(word: &str) -> Self {
        word.to_owned()
    }
}

trait KeyWording {
    fn is_key_word(&self) -> bool;
}
impl KeyWording for str {
    fn is_key_word(&self) -> bool {
        self.is_bare_string() && !self.contains(['.', '!', ':'])
    }
}

/// An entry whose value holds a separator with no word beside it: `home..config`,
/// `greeting.Hello.`, `address.::1`. Protos reads no chain in such a run and
/// leaves it one bare word, but in a map the key's word ends at the first dot,
/// and what follows the dot is the value, which has no other way to be written.
trait EntryForming {
    /// The entry as its key heading its value, or nothing where it is no such run.
    fn entry_form(&self, budget: &mut Budget) -> Result<Option<Datom>, Error>;
}
impl EntryForming for Datom {
    fn entry_form(&self, budget: &mut Budget) -> Result<Option<Datom>, Error> {
        use protos::BoundedProtosizable;
        let Form::Bare(run) = &self.form else {
            return Ok(None);
        };
        let Some((word, value)) = run
            .split_once('.')
            .filter(|(word, value)| word.is_key_word() && !value.is_empty())
        else {
            return Ok(None);
        };
        let at = self.path.child(1);
        let value = value
            .protosize_with(&mut budget.reader)
            .map_err(|error| Error {
                layer: ErrorLayer::Protos,
                path: at.clone(),
                kind: ErrorKind::Structural(error),
            })?
            .datom_form(at)?;
        Ok(Some(value.named_variant(self.path.clone(), word)))
    }
}

impl<K: Keying, V: Datomizable> Datomizable for BTreeMap<K, V> {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at.clone(),
            form: Form::Map(
                self.iter()
                    .enumerate()
                    .map(|(index, (key, value))| {
                        let entry = at.child(index as Integer);
                        let head = Symbol(key.as_word().to_owned());
                        Datom {
                            path: entry.clone(),
                            form: Form::FormVariant(FormVariant {
                                symbol: head,
                                datom: Box::new(value.datomize(entry.child(1))),
                            }),
                        }
                    })
                    .collect(),
            ),
        }
    }
}
impl<K: Keying, V: Composing> Composing for BTreeMap<K, V> {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        let entries = match &datom.form {
            Form::Map(entries) => entries,
            found => {
                return Err(Error::composition(
                    datom.path.clone(),
                    ErrorKind::Form {
                        expected: "Map".into(),
                        found: found.form_name().to_owned(),
                    },
                ));
            }
        };
        let mut map = Self::new();
        for entry in entries {
            let formed = entry.entry_form(budget)?;
            let entry = formed.as_ref().unwrap_or(entry);
            let (head, body) = entry.variant(budget, "Variant")?;
            if !head.is_key_word() {
                return Err(Error::composition(
                    entry.path.clone(),
                    ErrorKind::Value {
                        expected: "map key word".into(),
                        value: head.to_owned(),
                    },
                ));
            }
            match map.entry(K::from_word(head)) {
                Entry::Occupied(_) => {
                    return Err(Error::composition(
                        entry.path.clone(),
                        ErrorKind::DuplicateKey {
                            key: head.to_owned(),
                        },
                    ));
                }
                Entry::Vacant(place) => {
                    place.insert(body.compose(budget)?);
                }
            }
        }
        Ok(map)
    }
}
