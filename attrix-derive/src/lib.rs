#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod group;
mod input;
mod model;
mod own_self;
mod table;

use syn::{DeriveInput, parse_macro_input};

/// Makes a struct a group of words, which an attribute is read into.
///
/// Each field is a word, of the field's name, and its type says what the word holds. A plain type
/// is required; `Option`, `Flag`, `Switch`, `List` and `Each` are not. The `///` of a field is its
/// line in the table of words. All of a struct's words are checked where it stands: two of one name
/// do not compile.
///
/// # On the struct
///
/// | | |
/// |---|---|
/// | `name = x`, `name(x, old_x)` | the attribute that it is read from, and its other names. Writes `from_attributes`, `read_attributes`, `read_group` and `Parse` |
/// | `contexts(on_type, on_field = "a field")` | the places that it is read at, and how a text calls them. `Cx::new` is given one, and `from_attributes` and `Parse`, which have none, are not written |
/// | `elsewhere(TypeWords = "a type")` | another group, whose words are refused with "`x` is for a type" |
/// | `key = word` | the word that tells two entries of an `Each` apart |
/// | `of = "library"` | whose the features are; otherwise it is the first `name`, or the crate |
/// | `crate = ::path` | where attrix is |
///
/// # On a field that is a word
///
/// | | |
/// |---|---|
/// | `name = type` | another name |
/// | `was(a, b)` | names of earlier versions, which are refused with "`a` is now `x`" |
/// | `default`, `default = value`, `default = "path::to::f"` | the value if the word is not written |
/// | `main` | `word = value` of the whole struct sets this field |
/// | `needs(a, b = true)` | the word needs those, and `b` not as `b = false` |
/// | `not_with(a, b)` | the word stands beside none of those |
/// | `only(on_field)` | the contexts that have the word |
/// | `feature = "rand"` | the word is refused without that feature of the macro's crate |
///
/// # On a field that is a group
///
/// | | |
/// |---|---|
/// | `flatten`, `flatten(context = on_field)` | the words of the field's type stand beside the others, read in the context that is given |
/// | `hide(a, b)` | the user does not have these words |
/// | `rename(a = b)` | the user writes `b` for the group's `a` |
/// | `fix(a, b = value)` | the group gets these, and the user does not have them |
///
/// A value of `fix` ends at a comma. One that has a comma of its own stands in quotes.
#[proc_macro_derive(Attrix, attributes(attrix))]
pub fn attrix(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
  let input = parse_macro_input!(input as DeriveInput);
  expand(input)
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
  let input = own_self::named(input)?;
  let of = model::Container::read(&input)?;
  match &input.data {
    syn::Data::Struct(data) => Ok(group::expand(
      &of,
      &model::Body::read(&input.ident, &data.fields)?,
    )),
    _ => Err(syn::Error::new(
      input.ident.span(),
      "`Attrix` is for a struct with named fields",
    )),
  }
}

#[cfg(test)]
mod tests;
