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
