# datom-codec

The pure-data dialect on protos. Datom carries data, strictly typed, and its
whole work is serialization and deserialization. Schema-driven and positional:
the reader walks the expected type, writing is the exact reverse projection,
and all naming lives in the type; the text carries only the data.

```
{ Ada 1990 { «12 Rue de la Paix» Paris 75002 } [ Author Reviewer.{ 2024 17 } ] }
```

## In and out

```rust
let person: Person = Potential::<Person>::from(text).actualize(&mut budget)?;  // may fault
let text: String = person.datomize(Path::root()).protosize().textualize();      // cannot
```

`Potential<T>` holds the text, the reader tree once it has one, and actualizes
by protosize, datomize, compose. The ascent is total.

## The datom

`Datom` is a `Form` at a `Path`: `Struct`, `Vector`, `Map`, `FormVariant` (a
symbol and a datom), `Bare`, or `String` (guillemets). A datom's path
is where it sits: a struct's, vector's or map's child *i* is at `child(i)`, and
a variant's body is at `child(1)`, the convention protos states.

A datom has no parenthesis and no enclosure beyond `{ }`, `[ ]` and `⦃ ⦄`.
Protos 0.37 reads `( )` as the `Yielding` enclosure, and `⟨ ⟩`, `⟬ ⟭`, `⟪ ⟫`,
`‹ ›`, `⦅ ⦆` as enclosures of structures, as it reads `< >` and `⟦ ⟧`; a datom
refuses each of them where it is read as a form, never reading it as a string.
`⦃ ⦄` is the map, and every position that is not a map refuses it, as a
`Form` error naming `Map`. A
parenthesis is refused with `Form { expected: "Datom boundary", found:
"Parentheses" }`; every other is refused with `Form { expected: "Datom
enclosure", found: <the enclosure's name> }` (`Directional`, `Formal`,
`Faceted`, `Shielded`, `Nested`, `Glancing`, `Enveloping`).
Inside guillemets, every such glyph is literal content.

The canonical print is Protos 0.37's limited mode. When a headed structure
goes vertical, its opener stays with its head and its elements follow two
spaces in:

```datom
Locked.{
  442
  [ /abs ]
  «why I hold it» }
```

What a structure means — struct, vector, string, integer, decimal, variant — is
said by the position it sits in, never by the structure alone. `3.14` is a
headed structure to protos; a Decimal position rejoins it, a String position
reads it as the text `3.14`, and an Integer position refuses it.

## The kinds

`Datomizable::datomize(at)` projects a value into a datom at a path.
`Composing::compose(datom, budget)` reads one back. Both are derived, by
`#[derive(Datomizable, Compositional)]`, with no attributes, for any Rust struct or enum: field order is position order, a
field's type is the position's type, a variant carrying nothing is its head
alone, a single-field variant carries its type's own form, and a multi-field
variant carries an inline struct. Hand-written impls are reserved to the
intrinsics: `String`, `i64`, `Decimal`, `bool`, `Vec`, `BTreeMap`, `Option`,
`Result`, `Box`, the tuples, and the protos intrinsics, including `Position` and
the types errors carry.

`Decimal` is the finite decimal, and `f64` bears no datom kind. A datom
decimal is finite and point-mandatory; a bare `f64` is neither, so it has no
datom text and no position reads one back. `Decimal` holds its float privately
and admits only a finite value, which is why it is `Eq`, `Hash` and `Ord` where
`f64` is none of them.

The datom composes; the type states its positions. A type whose form is a
struct bears `Compositional`: it declares `ARITY` and builds itself from
`Positions` in order, and reads nothing. The reading — the budget it spends,
the arity it demands, the positions it hands out, and the path it refuses at —
is `Composable::compose_positions` on the datom, written once. A multi-field
variant's payload is a positional type with no name of its own, so it is read
as the tuple it is; the tuples bear `Compositional` for arities two to twelve.

## Maps

A map is `BTreeMap<K, V>`: sorted by key, each key at most once. It is written
as a `⦃ ⦄` enclosure, every entry a headed node in key order, the key's one
word as the head and the value after the dot:

```datom
⦃ build.42 deploy.43 ⦄
```

An empty map is `⦃⦄`. The canonical print hangs the entries, as it hangs any
enclosure of headed elements (`⦃ build.42` and `deploy.43 ⦄` on two lines);
`compact` writes the one line above, and both read back.

A key is a type that bears `Keying`, its one word and back: `as_word` gives
the head of the key's entry, and `from_word` makes the key from the head read.
A word has no whitespace, no delimiter and no separator glyph (`.`, `!`, `:`).
`String` bears it, and a newtype over `String` delegates both to its string. Reading refuses, each at the entry's path: a child that is
not headed (`Form`, expected `Variant`), a head that is not one word (`Value`,
expected `map key word`), and a key read twice (`ErrorKind::DuplicateKey`,
naming the key). Entries are read in any order and held in key order. Writing
is total: each key is written as its compact text, the head of its entry, and a
key is one word.

The key's word ends at the first dot, so a value with a separator at an edge
stands bare after it, as it does anywhere: `⦃ home..config greeting.Hello. ⦄`.

## Strings

A string has one writing. It stands bare when it is nonempty and holds no
whitespace and no delimiter glyph (the semicolon, which opens a comment, is
one). Syntax characters are content in a String position, so `gpt-5.6-luna`,
`.a`, `a..b`, `a:.b` and `5::7/128` stand bare. Every other string is written in
guillemets: the empty one, `«»`, and one that holds whitespace or a delimiter
glyph, `«two words»`, `«a;b»`, `«{x}»`; an unbalanced guillemet in it is escaped
with a backslash.

What stands bare is refused in guillemets, wherever it is read and whatever
type its position reads. The refusal names the string and says how it is
written:

```
[ a «b» ]                      ; read as Vector<String>
{ Datom [ 1 ] Value.{ «a string without a space is written bare, not in guillemets» b } }
```

The rule is held in one place, `BareStringSyntax`, which the writer and the
reader both ask. A `Datom` made by hand is written by it too.

## Errors

An `Error` names the layer that raised it — `Protos`, `Datom`, `Composition` —
the path of the datom where it arose, and its kind: `Budget`, `Structural`,
`Form`, `Arity`, `Value`, `Variant`, `DuplicateKey`. Errors are themselves datomizable, and
`Potential::reader_extent(path)` resolves an error's path back to the protos
node, and so to the extent in the text. An `Error`, like `protos::Extent` and
`protos::Error`, is a struct and is written without a head: `{ 2 3 }`.

```
[ 1 x ]                        ; read as Vector<Integer>
{ Composition [ 1 ] Value.{ Integer x } }
```

## Budget

`Budget` bounds a composition: `remaining` nodes, a composition depth, and the
protos `ReaderBudget` for the parse. Every composition path spends, the bare
variant included.

## Open enums

An open enum takes a variant added while the system runs. Its fixed variants
are Rust variants; every other word is held in one arm of
`OpenEnumAdded<E, C>`, where `C` is what every variant carries, or `()`:

```rust
#[derive(Clone, Debug, PartialEq, Eq, Hash, OpenEnum, Datomizable, Compositional)]
enum Role { Direction(Domain), Design(Domain), Added(OpenEnumAdded<Role, Domain>) }
```

A word in an open enum's position is one of two kinds, told apart by its
initial. A capitalized word is a fixed variant, written as a variant is,
`System` or `Design.System`. An uncapitalized word is a camel ID, a minted
word, written bare with no variant head and made only through
`OpenEnumAdding::adding`: an ASCII lower-case letter, then ASCII letters and
digits (`weaving`, `logosOne`, `criomOS2`), a `CamelId`. Both are values of the
open enum, and a minted word can never equal a fixed one, since their initials
differ. A capitalized word that is not a fixed variant is refused when read,
as an unknown variant (`ErrorKind::Variant`).

An open enum that carries nothing writes a minted word bare, `weaving`, and
reads it back as the added arm. An open enum whose variants carry a type has no
written form yet for a minted word, so it mints none: making or reading its
added arm is refused, `OpenEnumRefusal::CarriedMintHasNoForm` (`OpenEnum::MINTING`
is `OpenEnumMinting::Unformed` there), while its fixed variants read and write
as `Design.System` does. A word's form is checked where text is read, and
nowhere else: an archive gives back a stored word as it is. Whether a word was
ever added is asked of the words a Nexus keeps, `OpenEnumVariants<E>`, through
`OpenEnumRegistering<E>`.

## Anatomy

| module | what |
|---|---|
| `core` | the datom, the budget, the errors, the kinds, `Potential` |
| `composition` | protos to datom, the intrinsics, the scalars |
| `map` | `BTreeMap` as a `⦃ ⦄` enclosure of headed entries, and `Keying` |
| `projection` | datom to protos; protos assigns the extents of its canonical print |
| `dropping` | iterative drop of the datom tree |

No free functions, no inherent impls, no zero-sized bearers: `nix flake check`
carries the guards, with build, test, fmt, clippy and doc. Every walk is
iterative.

`datom-codec.logos` and `datom-codec-kinds.logos` state the datom anatomy of the
public types and kinds. The crate is hand-written because Logos cannot yet state
borrowed receivers, generic capabilities such as `compose<T: Composing>`, or a
kind with a parameter such as `Actualizing<T>`, and because a generated `Datom`
would derive onto itself the kinds that read it. A capability's input is a kind:
a `Path` is `Branchable` (`Path::root()`, `at.child(0)`), a `Budget` `Budgeted`, the `Positions` of a struct form
`Positional`, and a `Datom` `Composable`. The kinds file declares only kinds, so
its Rust is generated into `generated/datom-codec-kinds.rs` and committed:
`tests/kinds.rs` compiles it against this crate's types, the generated
associations asserting that each type bears its kind, and the `generated-kinds`
Nix check regenerates it with the pinned logos-zero and holds the committed file
to it. The `checked-anatomy` check holds `datom-codec.logos` to the same
logos-zero; its kinds section is empty, the kinds having their one home in the
kinds file.

The generated file ends in its contract digest, a `::signal::ContractDigest`,
so Signal is a dev-dependency, for `tests/kinds.rs` alone. No wire uses that
digest, and Signal is never a normal dependency: with its feature `datom` it
depends on this crate.
