# Changelog

All notable changes to this workspace are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it.

## Unreleased

- Tables of words, and a check at compile time that no word is there twice.
- Reading of attributes through a table: every fault with its place, near names, rules between words,
  words that a layer hides, renames or fixes.
- Kinds of values: `Arg`, `Func`, `Text`, `Flag`, `Switch`, integers, syntax, `Option`, `Given`, `List`
  and `Each`, and `kind!` for more.
- Writing of a group as the words that are read as it, and a fault if there are none.
- `#[derive(Attrix)]` for structs: the words of the fields, groups that are flattened (`hide`,
  `rename`, `fix`, a context of their own), and the ways in from an attribute.
- `#[derive(Attrix)]` for enums: words of which one may be there, alone, with a value, with fields, or
  as the words of a group.
- `join`: several entries of a word are read as one. A fault for a word that is given twice has both
  places.
- `needs_one_of`, and a `note` of the author with a rule.
- `no_eq` and `no_empty` refuse a form of a word, and `was` names the form to write now.
- A flattened group may stand in a `Box`, and a group in a word may call the contexts by names of its
  own.
- `no_alone`, and `allow_same` for a `List` or an `Each` in which the same may stand twice.
- `Cx::places` gives the places of a word, for the checks that an author makes after the reading.
