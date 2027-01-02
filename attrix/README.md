# attrix

Reads the words of a macro's attributes into structs.

A derive or attribute macro says which words its attribute takes by writing a struct: each field is
a word, and its type is what the word holds. attrix reads the attribute into that struct, collects
every fault with its place, and writes a value back as an attribute. Structs can be flattened into
one another, and two that share a word do not compile.

It is under construction, and nothing is released yet.

```rust
use attrix::{Arg, Attrix, Flag, Func, syn};

/// `#[fuzz(type = u32, range = 1..=100, with = Price::new)]`
#[derive(Attrix, Clone)]
#[attrix(name = fuzz)]
struct Field {
  /// Leaves the field out.
  skip: Flag,
  /// The type that is made first.
  #[attrix(name = type)]
  ty: Option<syn::Type>,
  /// The values that are made.
  range: Option<Arg>,
  /// The function that makes the field's value.
  with: Option<Func>,
}

fn words(field: &syn::Field) -> syn::Result<Field> {
  let at = syn::spanned::Spanned::span(field);
  Field::from_attributes(at, &field.attrs)
}
```

Each field is a word. Its type says what the word holds, and whether it has to be there. The
documentation of the derive has all that can be said of a struct and of a field.

A struct read from an item (`on = DeriveInput`, ..) declares either `runtime = ::demo` or
`no_runtime`. With `runtime = ..`, users get `crate = path` (bare or quoted), a field of type
`Runtime` writes `<path>::__private` via `ToTokens`, and `attrix::test::beside_private` checks that
emitted tokens do not bypass `__private`.

## Minimum supported Rust version

1.87. A major version of `syn` is a major version of attrix, which re-exports it.

## License

MIT or Apache-2.0, at your option.
