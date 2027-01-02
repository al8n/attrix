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
- More kinds: `bool`, `char`, `String`, `PathBuf`, floats, more types of `syn`, `Rc`, `Arc` and sets.
- A word that stands one level too high or too low is told where it belongs, and the derive's own
  words have near names. `nearest` finds the nearest name for a check of the author's.
- `Cx::add` and `Cx::check` collect the author's own errors beside the faults of the reading.
- `rename_all`, `skip`, and a `default` of the whole struct.
- `map`, `try_map` and `with`: a function makes the field from what is read.
- `alone` and `eq`: what a group's word means with nothing behind it, and a function that reads
  `word = ..`.
- `Named` and maps: values under names that the user chooses. `rest` takes the words that no table
  knows, and `Any` is a word of which nothing is known.
- `Given` has the places of all entries that were joined, and may stand in an `Each` and be flattened.
  `Cx::places` finds a word below any place, and `Cx::in_context` reads an item in another context.
- `runtime = ..` and `no_runtime` on item readers, the `Runtime` kind (writing `<path>::__private`),
  and `attrix::test::beside_private`.
- `Fault::set_hint` / `Cx::faults_mut` for author hints in the same error, context-scoped `no_alone`
  and `no_empty`, naming a single required option in form faults, suppressing missing-option faults
  after renamed words, and requiring a word delimiter in pre-value word scans.
- The kinds `Bounds`, `Attrs`, `Typed` and `WordsOf`, a list of the words that a group has.
- A crate that depends on attrix builds without the feature `extra-traits` of `syn`.
- `on = ..`: a struct is read from a whole item, its words, its parts and its elements, with all faults
  in one error. `shapes` says which items a macro is for, and `carry` hands attributes on.
- `from_args`: the same for an attribute macro.
- `Used` says which parameters of an item a type uses. `is_item`, `name_self` and `where_clause` go with it.
