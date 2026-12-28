# Upgrades

## 0.43.1 (derive 0.36.1)

The declarations are `datom-codec.logos` and `datom-codec-kinds.logos`, and
the checks run Logos Zero 55.0.0; they ran Ethos Zero 34.3.0. Logos Zero reads
its limits from `nexus/logos-zero.datom`, so the checks now carry one in
`checks/configuration` and pass it as `XDG_CONFIG_HOME`.

The generated Rust of the kinds is as before but for the contract digest it
now ends in, `DIGEST`, a `::signal::ContractDigest`, whose value is
`ContractDigest(-5118064657435700449)`. Datom Codec had no digest before, and
no wire uses this one. Its type is why Signal 20.0.1 is a dev-dependency,
which `tests/kinds.rs` alone reads. Nothing changes for a consumer: the
library, its derive and their public names are as before, and Signal is not
among their dependencies. The pin of Protos is as before.

## 0.43.0 (derive 0.36.0)

Breaking in Rust: `Form::Variant(symbol, datom)` becomes
`Form::FormVariant(FormVariant { symbol, datom })`. Import the public
`FormVariant` struct. The derive constructs the same record; the form's
name in diagnostics is still `Variant`. `Form` and `Datom` are not archived.

Repin Protos to 0.38.0 with this release. Unclosed structural errors now
write a delimiter name, for example `Unclosed.Brace` rather than
`Unclosed.«{»`. An archive of that error, including one nested in
`ErrorKind::Structural`, cannot be exchanged with the old Protos version.
Ordinary datoms still read and write the same way.

## 0.42.0

A string without a space is refused in guillemets. A string that stands bare,
which is nonempty and holds no whitespace and no delimiter glyph, was written
bare and read either way; `«Handover»` is now an error where it is read, at any
position, in the Datom layer, at the string's path:
`Value.{ «a string without a space is written bare, not in guillemets» Handover }`.
`«»`, `«a;b»` and `«{x}»` are read as before. Writing is unchanged, but for a
`Datom` made by hand: `Form::String("Handover")` is written bare too.

A map's value may hold a separator at an edge: `⦃ home..config ⦄`,
`⦃ greeting.Hello. ⦄` and `⦃ address.::1 ⦄` were written so and refused when read.
The key's word ends at the first dot, and what follows is the value.

The word of an open enum is checked where text is read, no longer where an
archive is: `CamelId`, `OpenEnumAdded` and `OpenEnumVariants` come back from
rkyv as they were stored. Their archived layout is unchanged.

No type changes, and nothing that is archived does. To deploy: write bare, in
every text the new reader is given, each string that stands bare: settings,
stored datoms, commands, the format strings that build a datom by hand.

## 0.41.1

The public Ethos anatomy spells the string form variant `String` instead
of `String.String`; Ethos Zero 42 supplies the built-in string payload by
name. The Rust implementation and datom wire format are unchanged.

## 0.41.0

A map is a datom. `BTreeMap<K, V>` is written as a `⦃ ⦄` enclosure (Protos's
`Ceremonial`), each entry a headed node in key order, the key's one word as the
head: `⦃ build.42 deploy.43 ⦄`. An empty map is `⦃⦄`.

- `Form::Map(Vec<Datom>)` is the new form of a map, its entries `Form::Variant`
  at the map's `child(i)`. A `match` on `Form` takes one more arm.
- `Keying` is the new trait a key bears: `as_word` gives the word that heads
  the key's entry, and `from_word` makes the key from the word read. `String`
  bears it; a newtype over `String` delegates both to its string.
  `BTreeMap<K, V>` is `Datomizable` and `Composing` for `K: Keying`.
- `ErrorKind::DuplicateKey { key }` is the new refusal of a key read twice. A
  `match` on `ErrorKind` takes one more arm.
- Reading refuses a child that is not headed (`Form`, expected `Variant`) and a
  head that is not one word (`Value`, expected `map key word`). Writing stays
  total: a key is written as its compact text, which for a key of one word is
  that word.
- `⦃ ⦄` is still refused wherever a map is not expected, but by the position
  that reads it, as `Form { expected, found: "Map" }` in the Composition layer,
  no longer as `Form { expected: "Datom enclosure", found: "Ceremonial" }` in the
  Datom layer. `Datom` forms the enclosure as a map, so the other glyph pairs
  keep the Datom-layer refusal.

To deploy: bump datom-codec to this release; add the `Map` arm wherever `Form`
is matched exhaustively and the `DuplicateKey` arm wherever `ErrorKind` is.

## 0.40.0

Protos is pinned at 0.37.0 (`e1d7e966f5c2fbaa62c6fa543f1717f461eaa2a3`), which
changes the canonical text of a headed structure that goes vertical: the
opener stays on the head's line and the elements sit two spaces in from where
the headed element starts, instead of hanging beneath the first element.
`Locked.{ 442\n         [ /abs ]\n         «why I hold it» }` is now
`Locked.{\n  442\n  [ /abs ]\n  «why I hold it» }`; a structure of leaves, such as
`Locked.{ 442 MyLock }`, stays on one line.
Nothing else changes: reading is unchanged, and the generated kinds are
identical.

To deploy: repin protos to 0.37.0 and datom-codec to this release, keeping one
protos in the graph; reprint every committed text that holds a headed vertical
print.

## 0.39.1

The kinds file imports its crate rooted, `:crate:[ Datom Budget Error Form Path
Positions Potential ]`, and the anatomy file imports Protos rooted,
`:protos:[ Extent Protos ReaderBudget Separator Symbol ]`, so both read in
Ethos Zero 33. Nothing else changes: the generated kinds are identical.

## 0.39.0

Protos is pinned at 0.36.0 (`c5127227922ed4cb827491f3125ca9e7fd93ed8d`), which
requires this release: datom-codec 0.38.0 does not build against it.

- A parenthesis is no longer opaque text: Protos reads `( )` as the `Yielding`
  enclosure. A datom still has no parenthesis, and refuses it where it
  refused the opaque one, with the same error (`Form { expected: "Datom
  boundary", found: "Parentheses" }`), at the enclosure's path.
- Six more glyph pairs are enclosures in Protos 0.36.0: `⟨ ⟩`, `⟬ ⟭`, `⟪ ⟫`,
  `‹ ›`, `⦃ ⦄`, `⦅ ⦆`. A datom has no meaning for them and refuses each
  where a form is read, as it refuses `< >` and `⟦ ⟧`: `Form { expected:
  "Datom enclosure", found: <name> }`, the name being the enclosure's, now
  `Directional` and `Formal` for the angle and white bracket (formerly
  `Angled` and `WhiteBracketed`) and `Faceted`, `Shielded`, `Nested`,
  `Glancing`, `Ceremonial`, `Enveloping` for the new ones.
- The `found` names in these errors changed with Protos' renaming; a consumer
  that matches `found == "Angled"` or `"WhiteBracketed"` matches `"Directional"`
  and `"Formal"`.

To deploy: repin protos to 0.36.0 and datom-codec to this release; repin
datom-codec's consumers together, since Protos 0.36.0 renames `Enclosure`'s
variants and drops `boundary` from `Protos::Opaque`.

## 0.38.0 (derive 0.35.0)

Open enums: a minted word is an uncapitalized camel ID, written bare. A word in
an open enum's position is a fixed variant when capitalized and a minted word
when uncapitalized (`weaving`, `ethosOne`, `criomOS2`); a minted word can never
equal a fixed one, since their initials differ.

- `VariantName` is now `CamelId`: an ASCII lower-case letter, then ASCII
  letters and digits. `OpenEnumRefusal::InitialNotCapital` is now
  `InitialNotLowercase`, and `Fixed` is gone: a capitalized word is refused as
  a minted one by `InitialNotLowercase`, and the derive refuses a fixed variant
  that is not capitalized.
- An open enum that carries nothing writes and reads a minted word bare,
  `weaving`. A capitalized word that is not a fixed variant is refused when
  read, as `ErrorKind::Variant`.
- An open enum whose variants carry a type mints no word: a minted word has no
  written form yet. `OpenEnumAdding::adding`, `OpenEnum::named`,
  `OpenEnumRegistering::add`, reading a text, and reading an archive refuse it
  with the new `OpenEnumRefusal::CarriedMintHasNoForm` (a text read reports
  `ErrorKind::Variant`). Its fixed variants read and write as before,
  `Design.System`. `OpenEnum` gains the associated const `MINTING`
  (`OpenEnumMinting::Bare` or `Unformed`), which the derive writes.
- Under `rkyv` an archived added word is checked again by the new rule.

Breaking: a minted word written capitalized no longer reads (it is an unknown
variant), and an archive keeping one no longer restores. Spell minted words
uncapitalized. No consumer outside Ethos Zero uses open enums; Ethos Zero's
open-enum fixture follows when it repins.

To deploy: repin datom-codec to this release.

## 0.37.0 (derive 0.34.0)

The derive that bears `Composing` is named `Compositional`, as the vision
writes it: `#[derive(Datomizable, Compositional)]`. It generates what it
generated: the `Composing` impl, and for a struct also the `Compositional`
impl. The two traits keep their names and meaning. `Composing` is borne by
every type a datom composes into, `Compositional` by a type that states its
positions. The macro is exported as `Compositional`, beside the trait of the
same name, as serde exports `Serialize`. The derive named `Composing` is gone,
with no alias.

`Path::root()` is new: `Branchable` has an associated function
`fn root() -> Self`, the empty path, so the root of a datom is written
`value.datomize(Path::root())` where `Branchable` is in scope.

Breaking for anyone writing the derive by hand: replace `Composing` with
`Compositional` in `derive(…)`, and in `use datom_codec::{…}` lists that import
the macro (keep `Composing` there where the trait is used). Ethos Zero emits
the new name from its next release, so code it generated needs regenerating
with that release. A hand implementation of `Branchable` adds `root`.

To deploy: repin datom-codec to this release.

## 0.36.0 (derive 0.33.0)

The text of three hand-written types changes: they are structs, and a struct
carries no head, as a derived struct never did. A head is a variant's alone.

- `datom_codec::Error` is written `{ Composition [ 1 ] Value.{ Integer x } }`,
  not `Error.{ Composition [ 1 ] Value.{ Integer x } }`.
- `protos::Extent` is written `{ 2 3 }`, not `Extent.{ 2 3 }`.
- `protos::Error` is written `{ { 0 1 } Empty }`, not `ProtosError.{ { 0 1 } Empty }`.

Each is a plain struct datom at its own path, so its children sit at
`child(0)`, `child(1)` and, for `Error`, `child(2)`; a refusal inside an
`Extent` is at `[0]` or `[1]`, no longer `[1, 0]` or `[1, 1]`. The headed forms
are refused as a form mismatch (expected `Struct`, found `Variant`), as any
struct refuses a variant. Each type's validation is unchanged.

To deploy: repin datom-codec to this release. Any stored or expected text of an
error or an extent drops the head; a headed text no longer reads. Any expected
error path inside an `Extent` loses its leading `1`.

## 0.35.0 (derive 0.33.0)

Open enums: an enum that takes a variant added while the system runs. Every
existing type, text form and archived layout is unchanged; the additions are
new items and a new derive.

- `VariantName`, a checked word: an ASCII capital, then ASCII letters and
  digits. It is made through `FromStr` or `TryFrom<String>`, is written bare,
  and under `rkyv` an archived word is checked again when it is read.
- `OpenEnum`, the trait of an open enum (`Carried`, `FIXED`, `named`,
  `variant_name`, `carried`), and its derive. An open enum keeps its fixed
  variants as Rust variants and holds every other word in one arm of
  `OpenEnumAdded<E, C>`, whose fields are private and which is made only
  through `OpenEnumAdding::adding`, refusing a fixed word. Every variant
  carries the same `C`, or `()`.
- The `Datomizable` and `Composing` derives read and write an open enum as a
  closed one is, `System` or `Design.System`: a fixed word reads as its fixed
  variant, any other well-formed word as the added arm. Reading checks the
  word's form alone; an ill-formed head is `ErrorKind::Variant`.
- `OpenEnumVariants<E>`, the words a Nexus added to one open enum, bearing
  `OpenEnumRegistering<E>` (`added`, `holds`, `add`, `admits`), and
  `OpenEnumRefusal`. Under `rkyv` an archived added arm or list of words is
  checked again when read: a fixed, ill-formed or twice-kept word is refused.

To deploy: repin datom-codec to this release. A generated contract that
declares an open enum depends on datom-codec with `rkyv` whether or not its
`datom` feature is on.

## 0.33.1

No text form, feature, archived layout or valid-value change, and one narrow
trait-implementation change that can break source compatibility for a custom deserializer, recorded here: `ArchivedDecimal`'s `rkyv::Deserialize<Decimal, D>`
impl was derived and generic over any `D: rancor::Fallible + ?Sized`; it is now written by hand and also
requires `D::Error: rancor::Source`. `rancor::Error`, `rancor::Failure` and `rancor::BoxedError` satisfy it (tests/decimal_archive.rs deserializes a `Decimal` through each); a hand-written
deserializer whose error is not a `Source` no longer type-checks against `Decimal`.

- Under the `rkyv` feature an archived `Decimal` is now read back through
  `Decimal::try_from`: a non-finite float in an archive is refused when the archive is read into a
  native value, directly or nested in any derived `Deserialize`, and a negative zero reads as zero.
  Before, the derived `Deserialize` copied the float unchecked, so `rkyv::from_bytes` admitted NaN
  and infinities. Valid archives read back as before and the bytes of every valid value are
  unchanged (tests/decimal_archive.rs compares them with a raw `f64` archive).
- Boundary kept: the borrowed `ArchivedDecimal` (reading the archived float without deserializing)
  is still only structurally validated.
- A consumer that read an archive holding a non-finite decimal now gets a `rancor` error where it
  got a value; no valid archive changes.

To deploy: repin datom-codec to this release; nothing else changes.

## 0.33.0

Breaking.

- protos 0.33.0: a bare unbalanced `«` inside a guillemet string, or a
  literal `\«`, now reads differently. A consumer holding datom text with
  either form re-reads it and updates the expectation.

To deploy: repin datom-codec (and protos to the same revision it pins,
3c7ade3), run the consumer's tests, and update any expected text that holds
an unbalanced `«` or a literal `\«`.

## 0.32.0

Breaking.

- protos 0.32.0: `textualize` of a projected datom writes the vertical
  canonical print, and a projected tree carries that print's extents (protos
  assigns them; this crate no longer measures a one-line layout). A consumer
  asserting a one-line reply of a nested datom updates the expectation or calls
  `protos::Compactable::compact`.
- The helper kinds are renamed to the kinds `datom-codec-kinds.ethos` names
  them: `Pathing` is `Branchable`, `Budgeting` is `Budgeted`, `Positioning` is
  `Positional`. A consumer importing one of them by name renames the import;
  code generated by the derives needs nothing, since the derive emits the new
  names.

To deploy: repin datom-codec (and protos to the same revision it pins), rename
any import above, run the consumer's tests, and update or compact any one-line
expected text.
