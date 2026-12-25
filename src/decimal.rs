//! The finite decimal.
//!
//! A datom decimal is finite and point-mandatory. The reader has always held
//! both halves of that — it refuses `NaN`, it refuses `inf`, and it refuses a
//! run with no point. The writer held neither: `f64::datomize` wrote whatever
//! `f64::to_string` gave it, so a non-finite value produced text that no
//! `Decimal` position would read back, silently.
//!
//! The terminal fix is not a check in the writer. It is a type in which the
//! unwritable value does not exist: [`Decimal`] holds its `f64` privately and
//! admits only a finite one. A writer that cannot be handed `NaN` cannot write
//! `NaN`, and there is no second place to keep the rule in step with the
//! reader.
//!
//! Finiteness buys the rest of the type's shape with it. Without `NaN`,
//! equality is reflexive, so `Decimal` is `Eq`; with `Eq` it is `Hash`, so a
//! contract value carrying one can be a map key; and the order is total, so it
//! is `Ord`. `f64` is none of those, and every generated type that reached one
//! lost them too.

use std::{cmp::Ordering, fmt, hash::Hash, hash::Hasher, str::FromStr};

use crate::*;

/// A finite decimal: no `NaN`, no infinity, and no `-0.0` distinct from `0.0`.
///
/// The inner `f64` is private. [`Decimal::try_from`] is the only way in, and
/// it refuses every value that has no datom text.
///
/// Under the `rkyv` feature the archived form is validated for its bit pattern by rkyv, and
/// reconstructing a `Decimal` from it goes through [`Decimal::try_from`], so a non-finite float in
/// an archive is refused when the archive is read into a native value (directly or nested in any
/// derived `Deserialize`) and a negative zero reads as zero. The borrowed `ArchivedDecimal` itself
/// is still only structurally validated: code that reads the archived float without deserializing
/// sees whatever bits the archive holds. The `Deserialize` is written by hand, safely and with
/// `Archive` and `Serialize` still derived, so the archived layout is unchanged; a
/// `bytecheck::Verify` impl would be an `unsafe trait`, which `unsafe_code = "forbid"` does not admit.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize))]
pub struct Decimal(f64);

/// The refusal of an archived float that is not a decimal. A local type, because the crate `Error`
/// is not a `std::error::Error` and rkyv's `Source` takes only one.
#[cfg(feature = "rkyv")]
#[derive(Debug)]
struct ArchivedNotADecimal(f64);

#[cfg(feature = "rkyv")]
impl fmt::Display for ArchivedNotADecimal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the archived float {} is not a decimal", self.0)
    }
}

#[cfg(feature = "rkyv")]
impl std::error::Error for ArchivedNotADecimal {}

/// Reading an archived decimal re-enters the one constructor.
#[cfg(feature = "rkyv")]
impl<D> rkyv::Deserialize<Decimal, D> for ArchivedDecimal
where
    D: rkyv::rancor::Fallible + ?Sized,
    D::Error: rkyv::rancor::Source,
{
    fn deserialize(&self, _deserializer: &mut D) -> Result<Decimal, D::Error> {
        let float = self.0.to_native();
        Decimal::try_from(float)
            .map_err(|_| <D::Error as rkyv::rancor::Source>::new(ArchivedNotADecimal(float)))
    }
}

/// A value that is not a decimal refuses in the crate's own vocabulary,
/// naming the Decimal position it fails and the text it would have been.
pub trait DecimalRefusing {
    fn not_a_decimal(&self) -> Error;
}

impl<T: fmt::Display> DecimalRefusing for T {
    fn not_a_decimal(&self) -> Error {
        Error::composition(
            Path::root(),
            ErrorKind::Value {
                expected: "Decimal".into(),
                value: self.to_string(),
            },
        )
    }
}

impl TryFrom<f64> for Decimal {
    type Error = Error;

    fn try_from(value: f64) -> Result<Self, Error> {
        if value.is_finite() {
            // `-0.0 == 0.0` but they hash and order apart, so the sign of zero
            // is normalized away here rather than left to break Eq/Hash/Ord
            // agreement further down.
            Ok(Self(if value == 0.0 { 0.0 } else { value }))
        } else {
            Err(value.not_a_decimal())
        }
    }
}

/// A decimal yields the finite float it holds.
pub trait Decimating {
    fn float(&self) -> f64;
}

impl Decimating for Decimal {
    fn float(&self) -> f64 {
        self.0
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

/// Sound because the value is finite: `NaN` is the only `f64` for which
/// equality is not reflexive, and no `Decimal` holds one.
impl Eq for Decimal {}

impl Hash for Decimal {
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        // Equal finite values with the sign of zero normalized have equal
        // bits, so this agrees with `PartialEq` as `Hash` requires.
        self.0.to_bits().hash(hasher);
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Total, again because the value is finite: `total_cmp` is a total order on
/// every `f64`, and over the finite ones it is the numeric order.
impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl fmt::Display for Decimal {
    /// Point-mandatory: a whole-valued decimal still carries its point, so the
    /// text reads back as a decimal and not as an integer.
    fn fmt(&self, form: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.0.to_string();
        form.write_str(&text)?;
        if text.contains('.') {
            Ok(())
        } else {
            form.write_str(".0")
        }
    }
}

impl Datomizable for Decimal {
    fn datomize(&self, at: Path) -> Datom {
        Datom {
            path: at,
            form: Form::Bare(self.to_string()),
        }
    }
}

impl Composing for Decimal {
    fn compose(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        Self::scalar(datom, budget)
    }
}

impl Scalar for Decimal {
    fn scalar(datom: &Datom, budget: &mut Budget) -> Result<Self, Error> {
        budget.spend(&datom.path)?;
        let text = match &datom.form {
            Form::Bare(value) => value.clone(),
            Form::FormVariant(FormVariant {
                symbol: whole,
                datom: fraction,
            }) => {
                budget.spend(&fraction.path)?;
                match &fraction.form {
                    Form::Bare(fraction) => format!("{}.{}", whole.0, fraction),
                    found => {
                        return Err(Error {
                            layer: ErrorLayer::Composition,
                            path: fraction.path.clone(),
                            kind: ErrorKind::Form {
                                expected: "Bare".into(),
                                found: found.form_name().to_owned(),
                            },
                        });
                    }
                }
            }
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
        text.parse::<Decimal>().map_err(|_| {
            Error::composition(
                datom.path.clone(),
                ErrorKind::Value {
                    expected: "Decimal".into(),
                    value: text,
                },
            )
        })
    }
}

impl FromStr for Decimal {
    type Err = Error;

    /// Canonical datom decimal text: a mandatory point, ASCII digits on both
    /// sides, no leading plus, and no leading zero in the whole part except a
    /// lone `0`.
    fn from_str(text: &str) -> Result<Self, Error> {
        let (whole, fraction) = text.split_once('.').ok_or_else(|| text.not_a_decimal())?;
        let digits = whole.strip_prefix('-').unwrap_or(whole);
        let canonical = !digits.is_empty()
            && digits.chars().all(|character| character.is_ascii_digit())
            && (digits.len() == 1 || !digits.starts_with('0'))
            && !fraction.is_empty()
            && fraction.chars().all(|character| character.is_ascii_digit());
        if !canonical {
            return Err(text.not_a_decimal());
        }
        text.parse::<f64>()
            .map_err(|_| text.not_a_decimal())?
            .try_into()
    }
}
