//! Datomic: positional typed data over Protos.
//!
//! The datom dialect carries data, strictly typed. Schema-driven and positional:
//! the reader walks the expected type, writing is the exact reverse projection,
//! and all naming lives in the type. A [`Datom`] is the concept between the
//! protoform and the corporate value; a corporate type bears [`Datomizable`] and
//! [`Composing`] — stating its positions through [`Compositional`] when its form
//! is a struct — and is reached through [`Potential`] on the way in and
//! `textualize` on the way out. An open enum, whose variants are added while
//! the system runs, bears [`OpenEnum`] beside them. The derives are written
//! `#[derive(Datomizable, Compositional)]`, and a value is written out from the
//! root: `value.datomize(Path::root()).protosize().textualize()`.
//! Every fault names its layer, its path and its extent in the text.

mod composition;
mod core;
mod decimal;
mod dropping;
mod map;
mod open_enum;
mod positional;
mod projection;

pub use composition::{DatomForming, Scalar, Variantizing};
pub use core::{
    Actualizing, Branchable, Budget, Budgeted, Composable, Composing, CompositionDepthing,
    Compositional, Datom, DatomPositioning, Datomizable, Error, ErrorKind, ErrorLayer,
    ErrorRaising, Form, FormVariant, Naming, Positional, Positions, Potential, PotentialExtenting,
    ProtosExtenting,
};
pub use decimal::{Decimal, DecimalRefusing, Decimating};
pub use derive::{Compositional, Datomizable, OpenEnum};
pub use map::Keying;
pub use open_enum::{
    CamelId, OpenEnum, OpenEnumAdded, OpenEnumAdding, OpenEnumMinting, OpenEnumRefusal,
    OpenEnumRegistering, OpenEnumVariants,
};
pub use protos::Symbol;
pub type Integer = i64;
pub type Path = Vec<Integer>;
