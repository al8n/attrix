//! An item that is read whole: its words, its parts and its elements.

mod carry;
mod lists;
mod parts;
mod shape;
mod syn_items;
mod walk;

use proc_macro2::Span;
use syn::Attribute;

use crate::{cx::Cx, place::Place, table::Table};

pub use carry::{carry, carry_rest};
pub use lists::{Body, Fields, Param, Params, Style};
pub use parts::Docs;
pub use shape::{Shapes, shape};
pub use walk::{elements, from_args, from_item, has_args, read_args, read_item, take_off, words};

/// Something that has attributes, and that a struct with `#[attrix(on = ..)]` is read from.
///
/// ```
/// use attrix::{Attrix, Fields, Flag, syn};
/// use syn::{DeriveInput, Ident, Member, Type};
///
/// #[derive(Attrix)]
/// #[attrix(name = view, on = DeriveInput, runtime = ::demo, shapes(struct(named)))]
/// struct Input {
///   /// A part of the item: its name.
///   #[attrix(item)]
///   ident: Ident,
///   /// The path of the runtime crate, defaulting to `::demo`.
///   krate: attrix::Runtime,
///   /// A word, which holds a name too: `#[view(other = Map)]`.
///   other: Option<Ident>,
///   #[attrix(item)]
///   fields: Fields<Field>,
///   /// What the written code takes over.
///   #[attrix(carry(cfg, doc))]
///   carried: Vec<syn::Attribute>,
/// }
///
/// #[derive(Attrix)]
/// #[attrix(name = view, on = syn::Field)]
/// struct Field {
///   #[attrix(item)]
///   member: Member,
///   #[attrix(item)]
///   ty: Type,
///   skip: Flag,
/// }
///
/// let item = syn::parse_str("#[view(other = Map)] struct Words { #[view(skip)] a: u8, b: u16 }")?;
/// let input = Input::from_item(&item)?;
/// assert!(input.ident == "Words" && input.other.unwrap() == "Map");
/// assert!(input.fields.all[0].skip.0 && !input.fields.all[1].skip.0);
///
/// // All faults of the type and of its fields are one error.
/// let item = syn::parse_str("#[view(ohter = Map)] struct Words { #[view(skpi)] a: u8 }")?;
/// assert_eq!(Input::from_item(&item).err().unwrap().into_iter().count(), 2);
/// # Ok::<(), syn::Error>(())
/// ```
///
/// # A struct and an enum
///
/// [`Body`] reads both, where they have the same words. Where an enum has other words than a struct,
/// the author writes a struct for each, and chooses:
///
/// ```
/// # use attrix::{Attrix, Fields, Flag, syn};
/// # use syn::{Data, DeriveInput};
/// #[derive(Attrix)]
/// #[attrix(name = view, on = DeriveInput, no_runtime, elsewhere(OfEnum = "an enum"))]
/// struct OfStruct {
///   no_new: Flag,
///   #[attrix(item)]
///   fields: Fields<syn::Field>,
/// }
///
/// #[derive(Attrix)]
/// #[attrix(name = view, on = DeriveInput, no_runtime, elsewhere(OfStruct = "a struct"))]
/// struct OfEnum {
///   no_match: Flag,
///   #[attrix(item)]
///   variants: Vec<syn::Variant>,
/// }
///
/// fn derive(item: &DeriveInput) -> syn::Result<usize> {
///   match &item.data {
///     Data::Enum(_) => Ok(OfEnum::from_item(item)?.variants.len()),
///     // A union is refused, since it has no `Fields`.
///     _ => Ok(OfStruct::from_item(item)?.fields.len()),
///   }
/// }
/// # let item = syn::parse_str("#[view(no_new)] enum E {}").unwrap();
/// # assert_eq!(derive(&item).unwrap_err().to_string(), "`no_new` is for a struct");
/// ```
///
/// attrix has it for `DeriveInput`, `Variant`, `Field`, the parameters, `PatType`, which is an
/// argument of a function, and for the items that an attribute macro stands on.
#[diagnostic::on_unimplemented(
  message = "`{Self}` is no item that attrix reads",
  label = "this type has no attributes for attrix",
  note = "a struct or an enum is read as a `DeriveInput`, under an attribute macro too, and an \
          argument of a function as a `PatType`",
  note = "for a type of your own, implement `attrix::Item`"
)]
pub trait Item {
  /// How a text calls it: `a field`.
  const WHAT: &'static str;

  /// Its attributes.
  fn attrs(&self) -> &[Attribute];

  /// The same, to take some off.
  fn attrs_mut(&mut self) -> &mut Vec<Attribute>;

  /// The span of its name, where a fault about the whole item stands.
  fn name_span(&self) -> Span;

  /// How many items it is, itself and its elements.
  fn count(&self) -> u32 {
    1
  }
}

/// An item that is read, and where it stands among its siblings.
#[derive(Debug)]
pub struct At<'i, I> {
  item: &'i I,
  index: usize,
  place: Place,
  /// What its attribute is called, for a text.
  name: &'static str,
}

impl<'i, I> At<'i, I> {
  /// The item.
  pub fn item(&self) -> &'i I {
    self.item
  }

  /// Which one of its siblings it is, from 0: of the fields, the variants, the parameters or the
  /// arguments.
  pub fn index(&self) -> usize {
    self.index
  }

  /// Its place.
  pub fn place(&self) -> &Place {
    &self.place
  }

  /// The same in a struct that reads attributes of another name.
  #[doc(hidden)]
  pub fn named(&self, name: &'static str) -> Self {
    Self {
      item: self.item,
      index: self.index,
      place: self.place.clone(),
      name,
    }
  }

  /// An element of it. `number` counts the items from this one on.
  fn element<E: Item>(&self, item: &'i E, index: usize, number: u32, cx: &mut Cx) -> At<'i, E> {
    let place = Place::new(self.place.item() + number, Vec::new());
    cx.set_item(place.item(), item.name_span());
    At {
      item,
      index,
      place,
      name: self.name,
    }
  }
}

/// The groups that stand on an item and on its elements, and how a text calls each.
#[doc(hidden)]
pub type Levels = Vec<(&'static Table, &'static str)>;

/// A struct that is read from an item by itself says which runtime crate its written code names,
/// or that it has none.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
  message = "`{Self}` does not say which runtime crate it names",
  label = "add `runtime = ::my_crate` or `no_runtime` to `#[attrix(..)]` on `{Self}`",
  note = "a macro whose written code names items of a runtime crate sets `runtime = ::my_crate`, \
          so its users get `crate = ..` and `Runtime` writes `::__private`",
  note = "for a reader that writes no code of a runtime crate, write `no_runtime`"
)]
pub trait HasRuntime {}

/// Carries the lifetime of an item call so `HasRuntime` is checked only where a struct is read by
/// itself.
#[doc(hidden)]
pub struct RuntimeCheck<'a>(::core::marker::PhantomData<&'a ()>);

#[doc(hidden)]
pub trait Root<T: ?Sized> {}

impl<T: ?Sized + HasRuntime> Root<T> for RuntimeCheck<'_> {}

/// What a field with `#[attrix(item)]` may hold: a part of the item `I`.
///
/// The type says which part it is:
///
/// | Item | Parts |
/// |---|---|
/// | each | the whole item, [`Place`], `Span` of its name, [`Docs`], and `()`, which is nothing |
/// | `DeriveInput` | `Ident`, `Visibility`, `Generics`, [`Params<P>`](Params), [`Body<V, F>`](Body), `syn::Data`; [`Fields<F>`](Fields) for a struct alone, and `Vec<V>`, the variants, for an enum alone |
/// | `Variant` | `Ident`, [`Fields<F>`](Fields), `Option<Expr>`, which is its number |
/// | `Field` | `Option<Ident>`, `Member`, `Visibility`, `Type`, `Option<Expr>`, which is its default |
/// | `GenericParam` | `Ident`, [`Param`], which tells the three kinds apart |
/// | `TypeParam` | `Ident`, `Vec<TypeParamBound>`, `Option<Type>`, which is its default |
/// | `LifetimeParam` | `Lifetime`, `Vec<Lifetime>`, which are its bounds |
/// | `ConstParam` | `Ident`, `Type`, `Option<Expr>`, which is its default |
/// | `PatType` | `Option<Ident>`, `Pat`, `Type` |
/// | functions | `Ident`, `Visibility`, `Generics`, `Params<P>`, `Signature`, and `Vec<A>`, the arguments without `self` |
/// | `ItemTrait`, `ItemType`, `ItemImpl`, `ItemMod`, `ItemConst`, `ItemStatic` | `Ident`, `Visibility`, `Generics`, `Params<P>`, as each has them |
///
/// `P`, `V`, `F` and `A` are parts themselves, of a parameter, a variant, a field and an argument:
/// a struct with `on = syn::Field`, or `syn::Field` itself, or `Type`, or `()`.
///
/// Anybody can implement it for a type of their own. For one field, `with = f` beside `item` is
/// shorter.
#[diagnostic::on_unimplemented(
  message = "`{Self}` is no part of `{I}`",
  label = "the type of the field says which part it is",
  note = "every item has: itself, `Place`, `Span`, `Docs`, `()`",
  note = "`DeriveInput` has: `Ident`, `Visibility`, `Generics`, `Params<P>`, `Body<V, F>`, `Data`, \
          `Fields<F>` for a struct, `Vec<V>` for an enum",
  note = "`Variant` has: `Ident`, `Fields<F>`, `Option<Expr>`",
  note = "`Field` has: `Option<Ident>` or `Member`, `Visibility`, `Type`, `Option<Expr>`",
  note = "a struct is one of the item that its `on = ..` names; attributes are handed on by \
          `carry`, and `with = f` makes any other type"
)]
pub trait Take<I>: Sized {
  /// Takes it out of the item. `None` only if there is a fault, or an error, that says why.
  fn take(at: &At<'_, I>, cx: &mut Cx) -> Option<Self>;

  /// Takes the attributes off that [`take`](Self::take) reads, for a macro that gives the item back.
  fn take_off(_: &mut I) {}

  /// The same, but for those of the item itself.
  #[doc(hidden)]
  fn take_off_below(item: &mut I) {
    Self::take_off(item);
  }

  /// Whether it holds what the attribute says, which `carry` without names then leaves out.
  #[doc(hidden)]
  fn holds(_: &Attribute) -> bool {
    false
  }

  /// The groups that are read in it.
  #[doc(hidden)]
  fn levels(_: &mut Levels) {}
}
