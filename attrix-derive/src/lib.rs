#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod alike;
mod case;
mod choice;
mod fns;
mod group;
mod input;
mod item;
mod model;
mod own_self;
mod shapes;
mod table;

use syn::{DeriveInput, parse_macro_input};

/// Makes a struct, or an enum, a group of words, which an attribute is read into.
///
/// Each field is a word, of the field's name, and its type says what the word holds. A plain type
/// is required; `Option`, `Flag`, `Switch`, `List` and `Each` are not. The `///` of a field is its
/// line in the table of words. All of a struct's words are checked where it stands: two of one name
/// do not compile.
///
/// It may have parameters of every kind: lifetimes, types and constants, with bounds, defaults and a
/// `where` clause. A type that a word holds is bounded by `Value`, and one that is flattened by
/// `Words`. One that no word uses needs `Clone` alone, as the group itself does.
///
/// # What a field holds
///
/// | | |
/// |---|---|
/// | `Flag`, `Switch`, `bool` | `x`; `x` and `x = false`; `x = true`, which has to be there. For a word that turns something on, take one of the first two |
/// | integers, floats, `char`, `String`, `PathBuf` | `x = 1`, `x = "text"`. Take `Text` and not `String` where a fault of your own has to stand at the text |
/// | `Arg`, `Func` | a value, or a function: a path in quotes, or an expression. Take these and not `syn::Expr`, for which a quoted path is a text |
/// | a type of `syn` | `x = Vec<T>`, `x = "Vec<T>"`: types, paths, names, bounds, visibilities, `where` clauses, literals |
/// | `Option<T>` | a `T` that may be left out |
/// | `Given<T>` | a `T`, and where it was written. `Each<Given<T>>` says it of each |
/// | `List<T>`, `BTreeSet<T>`, `HashSet<T>` | `x = a`, `x(a, b)` |
/// | `Each<T>` | a group that stands there several times |
/// | `Named<T>`, `BTreeMap<K, T>`, `HashMap<K, T>` | `x(a = .., b = ..)`, with names that the user chooses |
/// | `Bounds` | `x = T: Copy`, `x = "T: Copy, U: Clone"`, `x(T: Copy, U: Clone)` |
/// | `Attrs` | `x(serde(skip), doc = "..")`: attributes to hand on |
/// | `Typed` | `x(id: u64, name: String)`: names with their types |
/// | `WordsOf<T>` | `x(a, b(c))`: names of the words that the group `T` has |
/// | `Any` | whatever follows the word |
/// | `Runtime` | a crate path (`::demo`, `"::demo"`), whose `ToTokens` writes `<path>::__private` |
/// | another struct or enum that derives `Attrix` | `x(..)` with its words |
/// | `Box<T>`, `Rc<T>`, `Arc<T>` | what `T` is |
///
/// `attrix::kind!` makes any other type one of these.
///
/// # On the struct
///
/// | | |
/// |---|---|
/// | `name = x`, `name(x, old_x)` | the attribute that it is read from, and its other names. Writes `from_attributes`, `read_attributes`, `read_group` and `Parse` |
/// | `contexts(on_type, on_field = "a field")` | the places that it is read at, and how a text calls them. `Cx::new` is given one, and `from_attributes` and `Parse`, which have none, are not written. A group that a word holds, or that is flattened, has those of the group that it stands in; it names them itself only to call them otherwise |
/// | `elsewhere(TypeWords = "a type")` | another group, whose words are refused with "`x` is for a type" |
/// | `key = word` | the word that tells two entries of an `Each` apart |
/// | `rename_all = "camelCase"` | the case of every word that has no `name`: `lowercase`, `UPPERCASE`, `snake_case`, `SCREAMING_SNAKE_CASE`, `camelCase` or `PascalCase`. A field's `_` stays in the first two, as it does in serde. Of an enum it is for the variants, and not for their fields |
/// | `default`, `default = value`, `default = "path::to::f"` | one value of the struct, which has what each word holds that is not written. A field's own `default` goes before it. Every field is `Clone` |
/// | `alone = value` | what the word means that holds the struct, with nothing behind it |
/// | `eq = f` | `f` reads what stands behind `word =`, where `main` is not enough. It is a `fn(ParseStream<'_>) -> syn::Result<Self>` |
/// | `of = "library"` | whose the features are; otherwise it is the first `name`, or the crate |
/// | `crate = ::path` | where attrix is |
///
/// # On a field that is a word
///
/// | | |
/// |---|---|
/// | `name = type` | another name |
/// | `was(a, b)` | names of earlier versions, which are refused with "`a` is now `x`" |
/// | `was(a = "x(b)")` | the same with the form that stands for it now: "`a` is now `x(b)`" |
/// | `default`, `default = value`, `default = "path::to::f"` | the value if the word is not written |
/// | `map(type = T, fn = f)` | a `T` is read, and `f(T)` is the field |
/// | `try_map(type = T, fn = f)` | the same with a `Result` of the field. Its error, which is `Display`, stands at the value |
/// | `with = f`, `with(fn = f)` | `f` reads what stands behind `word =`, for a type that is no `Value`. It is a `fn(ParseStream<'_>) -> syn::Result<Field>` |
/// | `main` | `word = value` of the whole struct sets this field |
/// | `needs(a, b = true)` | the word needs those, and `b` not as `b = false` |
/// | `needs_one_of(a, b)` | the word needs at least one of those |
/// | `not_with(a, b)` | the word stands beside none of those |
/// | `only(on_field)` | the contexts that have the word |
/// | `join` | the word may stand several times, and all of them are one: `x(a), x(b)` is `x(a, b)`. It holds a group; of an `Each`, the entries with a key stand for themselves |
/// | `no_eq` | the word is not written as `word = ..`, and a list with one entry is `word(a)` |
/// | `allow_same` | the same value of a `List`, or the same key of an `Each`, may stand there twice |
/// | `no_alone`, `no_alone(on_type)` | `word` without anything behind it is refused, everywhere or in the named contexts |
/// | `no_empty`, `no_empty(on_type)` | `word()` is refused, everywhere or in the named contexts |
/// | `feature = "rand"` | the word is refused without that feature of the macro's crate |
///
/// A function is a path in quotes, or an expression, such as a closure. `map` and `try_map` take
/// `write = g` beside `fn`, a `fn(&Field) -> T`, and `with(..)` takes one that gives a `TokenStream`.
/// Without it the value is read, and refused when it is written.
///
/// A rule takes `note = ".."` beside its words, `needs(type, note = "the type that it returns")`. It
/// stands behind the text of the fault: "`fn` needs `type`: the type that it returns". More rules of
/// one kind are written one after another, each with its note.
///
/// # On a field that is no word
///
/// | | |
/// |---|---|
/// | `skip` | no word fills the field, and no text names it. It holds its `default`, that of the struct, or `Default::default()`. What it holds is not looked at when the struct is written |
/// | `rest` | the words that no table knows, neither this one's nor that of a group: a `Named<V>`, or a map. `Named<Any>` lets them all through. A word that is nearly one of the group's is refused, and is the user's own if it stands in quotes: `"rper" = 1`. `allow_same` lets a name stand there twice |
///
/// # On a field that is a group
///
/// | | |
/// |---|---|
/// | `flatten`, `flatten(context = on_field)` | the words of the field's type stand beside the others, read in the context that is given. The type may be an `Option` or a `Box` of a group |
/// | `hide(a, b)` | the user does not have these words |
/// | `rename(a = b)` | the user writes `b` for the group's `a` |
/// | `fix(a, b = value)` | the group gets these, and the user does not have them |
///
/// A value of `fix` ends at a comma. One that has a comma of its own stands in quotes.
///
/// # An enum
///
/// Its variants are words of which one may be there, and one has to be. `label = text` is read for
/// a variant without a value, and `label(list(..))` for each of them; in a flattened field the words
/// of the variants stand beside the others.
///
/// | | |
/// |---|---|
/// | `Text` | the word alone: `text` |
/// | `List(T)` | the word with its value: `list = ..`, `list(..)`, as `T` has it |
/// | `Map { key: T }` | the word with a group, of these fields: `map(key = ..)`. Each field is `Clone` |
/// | `#[attrix(flatten)] Of(T)` | the words of the group `T`, without one for the variant |
///
/// A word is the variant's name in snake case. A variant takes `name`, `was`, `only`, `feature`,
/// `no_eq`, `no_alone`, `no_empty` and `allow_same`, as a field does, or what a flattened group takes; one with a value
/// takes `map`, `try_map` and `with`. `default` is for one without a value, which is then the one that
/// nobody has to write. `skip` is for one that no word gives, which may hold anything. On the enum
/// stand the words that a struct has, without `default`.
///
/// # A struct that an item is read into
///
/// With `on = DeriveInput` the struct is read from the whole item, and not from its attributes
/// alone: its words, its parts, and what is in it. The documentation of `attrix::Item` shows one, and
/// that of `attrix::Take` lists the parts of each item. Such a struct is no group: no word holds it,
/// and it is not flattened. Its words are fields as everywhere, and a word of the type of a part is a
/// word still.
///
/// On the struct, beside `name`, `contexts`, `elsewhere`, `rename_all`, `of` and `crate`:
///
/// | | |
/// |---|---|
/// | `on = DeriveInput` | the item: `DeriveInput`, `syn::Variant`, `syn::Field`, `syn::TypeParam`, `syn::PatType`, .. Writes `from_item` and `read_item`; for an attribute macro `from_args` and `read_args`, which take the arguments of the macro as the item's own words, and `take_off`, which takes the attributes that are read off the elements |
/// | `context = on_field` | the context that its words are read in. Without it, it is that of the `Cx`, and `from_item` is not written if the struct has contexts |
/// | `shapes(struct, enum)` | the items that the macro is for. Behind each may stand how the fields are written, `struct(named, unit)`: `named`, `tuple`, `newtype`, which is a tuple of one field, and `unit`; of an enum it is about each variant, and `not_empty` asks for one. For a variant it is `shapes(named, unit)` |
/// | `shapes(.., subject = "`View`", note = "..")` | what the texts begin with, and what stands behind them |
/// | `runtime = ::demo` | the default path of the macro's runtime crate. Brings the word `crate = path` (bare or quoted), which a field of kind `Runtime` takes without needing any option. Without such a field, `crate` is still taken and checked |
/// | `no_runtime` | says that a struct read by itself writes no code of a runtime crate. A struct read by `from_item`, `read_item`, `from_args` or `read_args` has to carry either `runtime = ..` or `no_runtime`; a part of another reader (such as a field or a variant) needs neither |
///
/// On a field:
///
/// | | |
/// |---|---|
/// | `item` | a part of the item. The field's type says which one |
/// | `item, with = f` | what `f` makes of the item, a `fn(&DeriveInput) -> syn::Result<Field>` |
/// | `carry(cfg, doc)` | the attributes of these names, in their order, in a `Vec<Attribute>`. An attribute may go to several fields |
/// | `carry` | those that no other field names, and that are neither read into words nor lines of a part of the type `Docs` |
/// | `carry(doc), with = f` | what `f` makes of them, a `fn(Vec<Attribute>) -> syn::Result<Field>` |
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
    syn::Data::Struct(data) if of.on.is_some() => {
      let on = of.on.as_ref().expect("it is there");
      item::expand(&of, on, &input, &data.fields)
    }
    syn::Data::Enum(_) if of.on.is_some() => Err(syn::Error::new(
      input.ident.span(),
      "an item is read into a struct. Where an enum has other words than a struct, write two of them, \
       and choose by the item's data",
    )),
    syn::Data::Struct(data) => Ok(group::expand(
      &of,
      &model::Body::read(&of, &input.ident, &data.fields)?,
    )),
    syn::Data::Enum(data) => choice::expand(&of, data),
    syn::Data::Union(_) => Err(syn::Error::new(
      input.ident.span(),
      "`Attrix` is for a struct with named fields and for an enum",
    )),
  }
}

#[cfg(test)]
mod tests;
