//! The elements of an item: fields, variants and parameters.

use syn::{
  Attribute, ConstParam, Data, DataEnum, DeriveInput, Field, GenericParam, LifetimeParam,
  TypeParam, Variant, punctuated::Punctuated,
};

use crate::{
  cx::Cx,
  item::{At, Item, Levels, Take, shape::refuse, syn_items::Generic},
};

/// How the fields of a struct or of a variant are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
  /// `{ a: A }`
  Named,
  /// `(A, B)`
  Tuple,
  /// Without any.
  Unit,
}

impl Style {
  pub(super) fn of(fields: &syn::Fields) -> Self {
    match fields {
      syn::Fields::Named(_) => Self::Named,
      syn::Fields::Unnamed(_) => Self::Tuple,
      syn::Fields::Unit => Self::Unit,
    }
  }
}

/// The fields of a struct or of a variant, in their order. `F` is what is read of each: a struct
/// with `on = syn::Field`, or a part, such as `Fields<syn::Type>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fields<F> {
  /// How they are written.
  pub style: Style,
  /// The fields.
  pub all: Vec<F>,
}

impl<F> Fields<F> {
  /// The fields.
  pub fn iter(&self) -> std::slice::Iter<'_, F> {
    self.all.iter()
  }

  /// How many there are.
  pub fn len(&self) -> usize {
    self.all.len()
  }

  /// Whether there are none.
  pub fn is_empty(&self) -> bool {
    self.all.is_empty()
  }
}

impl<F> IntoIterator for Fields<F> {
  type Item = F;
  type IntoIter = std::vec::IntoIter<F>;

  fn into_iter(self) -> Self::IntoIter {
    self.all.into_iter()
  }
}

impl<'f, F> IntoIterator for &'f Fields<F> {
  type Item = &'f F;
  type IntoIter = std::slice::Iter<'f, F>;

  fn into_iter(self) -> Self::IntoIter {
    self.iter()
  }
}

/// What is in a struct or in an enum. `V` is read of each variant, and `F` of each field of a
/// struct. A union is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body<V, F> {
  /// The fields of a struct.
  Struct(Fields<F>),
  /// The variants of an enum.
  Enum(Vec<V>),
}

/// The parameters of an item, in their order. `P` is read of each: [`Param`], a struct with
/// `on = syn::GenericParam`, or a part, such as `Params<syn::Ident>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params<P>(pub Vec<P>);

impl<P> Params<P> {
  /// The parameters.
  pub fn iter(&self) -> std::slice::Iter<'_, P> {
    self.0.iter()
  }
}

/// One parameter, by its kind. Each has the words and the parts of its own struct: `T` is one with
/// `on = syn::TypeParam`, `C` with `on = syn::ConstParam` and `L` with `on = syn::LifetimeParam`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Param<T = TypeParam, C = ConstParam, L = LifetimeParam> {
  /// `'a`
  Lifetime(L),
  /// `T`
  Type(T),
  /// `const N: usize`
  Const(C),
}

/// Reads all, also behind one that has a fault.
fn all<'i, E: Item + 'i, T: Take<E>, I>(
  at: &At<'i, I>,
  mut number: u32,
  elements: impl Iterator<Item = &'i E>,
  cx: &mut Cx,
) -> Option<Vec<T>> {
  let mut all = Some(Vec::new());
  for (index, element) in elements.enumerate() {
    let at = at.element(element, index, number, cx);
    number += element.count();
    match (T::take(&at, cx), &mut all) {
      (Some(one), Some(all)) => all.push(one),
      _ => all = None,
    }
  }
  all
}

fn fields<'i, F: Take<Field>, I>(
  at: &At<'i, I>,
  number: u32,
  fields: &'i syn::Fields,
  cx: &mut Cx,
) -> Option<Fields<F>> {
  Some(Fields {
    style: Style::of(fields),
    all: all(at, number, fields.iter(), cx)?,
  })
}

/// The number of the first field or variant.
fn first(item: &DeriveInput) -> u32 {
  1 + item.generics.params.iter().map(Item::count).sum::<u32>()
}

fn variants<'i, V: Take<Variant>>(
  at: &At<'i, DeriveInput>,
  data: &'i DataEnum,
  cx: &mut Cx,
) -> Option<Vec<V>> {
  all(at, first(at.item), data.variants.iter(), cx)
}

impl<F: Take<Field>> Take<DeriveInput> for Fields<F> {
  fn take(at: &At<'_, DeriveInput>, cx: &mut Cx) -> Option<Self> {
    match &at.item.data {
      Data::Struct(data) => fields(at, first(at.item), &data.fields, cx),
      _ => refuse(at, "a struct", cx),
    }
  }

  fn take_off(item: &mut DeriveInput) {
    if let Data::Struct(data) = &mut item.data {
      data.fields.iter_mut().for_each(F::take_off);
    }
  }

  fn levels(all: &mut Levels) {
    F::levels(all);
  }
}

impl<F: Take<Field>> Take<Variant> for Fields<F> {
  fn take(at: &At<'_, Variant>, cx: &mut Cx) -> Option<Self> {
    fields(at, 1, &at.item.fields, cx)
  }

  fn take_off(item: &mut Variant) {
    item.fields.iter_mut().for_each(F::take_off);
  }

  fn levels(all: &mut Levels) {
    F::levels(all);
  }
}

/// The variants.
impl<V: Take<Variant>> Take<DeriveInput> for Vec<V> {
  fn take(at: &At<'_, DeriveInput>, cx: &mut Cx) -> Option<Self> {
    match &at.item.data {
      Data::Enum(data) => variants(at, data, cx),
      _ => refuse(at, "an enum", cx),
    }
  }

  fn take_off(item: &mut DeriveInput) {
    if let Data::Enum(data) = &mut item.data {
      data.variants.iter_mut().for_each(V::take_off);
    }
  }

  fn levels(all: &mut Levels) {
    V::levels(all);
  }
}

impl<V: Take<Variant>, F: Take<Field>> Take<DeriveInput> for Body<V, F> {
  fn take(at: &At<'_, DeriveInput>, cx: &mut Cx) -> Option<Self> {
    match &at.item.data {
      Data::Struct(data) => fields(at, first(at.item), &data.fields, cx).map(Self::Struct),
      Data::Enum(data) => variants(at, data, cx).map(Self::Enum),
      Data::Union(_) => refuse(at, "a struct or an enum", cx),
    }
  }

  fn take_off(item: &mut DeriveInput) {
    Fields::<F>::take_off(item);
    Vec::<V>::take_off(item);
  }

  fn levels(all: &mut Levels) {
    V::levels(all);
    F::levels(all);
  }
}

impl<I: Generic, P: Take<GenericParam>> Take<I> for Params<P> {
  fn take(at: &At<'_, I>, cx: &mut Cx) -> Option<Self> {
    all(at, 1, at.item.params().params.iter(), cx).map(Self)
  }

  fn take_off(item: &mut I) {
    let params: &mut Punctuated<_, _> = &mut item.params_mut().params;
    params.iter_mut().for_each(P::take_off);
  }

  fn levels(all: &mut Levels) {
    P::levels(all);
  }
}

impl<T, C, L> Take<GenericParam> for Param<T, C, L>
where
  T: Take<TypeParam>,
  C: Take<ConstParam>,
  L: Take<LifetimeParam>,
{
  fn take(at: &At<'_, GenericParam>, cx: &mut Cx) -> Option<Self> {
    match at.item {
      GenericParam::Lifetime(param) => {
        L::take(&at.element(param, at.index, 0, cx), cx).map(Self::Lifetime)
      }
      GenericParam::Type(param) => T::take(&at.element(param, at.index, 0, cx), cx).map(Self::Type),
      GenericParam::Const(param) => {
        C::take(&at.element(param, at.index, 0, cx), cx).map(Self::Const)
      }
    }
  }

  fn take_off(item: &mut GenericParam) {
    match item {
      GenericParam::Lifetime(param) => L::take_off(param),
      GenericParam::Type(param) => T::take_off(param),
      GenericParam::Const(param) => C::take_off(param),
    }
  }

  fn take_off_below(item: &mut GenericParam) {
    match item {
      GenericParam::Lifetime(param) => L::take_off_below(param),
      GenericParam::Type(param) => T::take_off_below(param),
      GenericParam::Const(param) => C::take_off_below(param),
    }
  }

  fn holds(attr: &Attribute) -> bool {
    L::holds(attr) || T::holds(attr) || C::holds(attr)
  }

  fn levels(all: &mut Levels) {
    L::levels(all);
    T::levels(all);
    C::levels(all);
  }
}
