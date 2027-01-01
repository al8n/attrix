//! The items of `syn`, and the parts of each.

use proc_macro2::Span;
use syn::{
  Attribute, ConstParam, Data, DeriveInput, Expr, Field, FnArg, GenericParam, Generics, Ident,
  ImplItemFn, Index, ItemConst, ItemFn, ItemImpl, ItemMod, ItemStatic, ItemTrait, ItemType,
  Lifetime, LifetimeParam, Member, Pat, PatType, Signature, TraitItemFn, Type, TypeParam,
  TypeParamBound, Variant, Visibility, ext::IdentExt, spanned::Spanned,
};

use crate::{
  cx::Cx,
  item::{At, Item, Take},
};

/// How many items a list is.
fn len(all: impl ExactSizeIterator) -> u32 {
  u32::try_from(all.len()).unwrap_or(u32::MAX)
}

macro_rules! items {
  ($($ty:ident, $what:literal, |$item:ident| $span:expr $(, $count:expr)?;)*) => {$(
    impl Item for $ty {
      const WHAT: &'static str = $what;

      fn attrs(&self) -> &[Attribute] {
        &self.attrs
      }

      fn attrs_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attrs
      }

      fn name_span(&self) -> Span {
        let $item = self;
        $span
      }

      $(fn count(&self) -> u32 {
        let $item = self;
        1 + $count
      })?
    }
  )*};
}

items! {
  DeriveInput, "a type", |item| item.ident.span(),
    len(item.generics.params.iter()) + match &item.data {
      Data::Struct(data) => len(data.fields.iter()),
      Data::Enum(data) => data.variants.iter().map(Item::count).sum(),
      Data::Union(_) => 0,
    };
  Variant, "a variant", |item| item.ident.span(), len(item.fields.iter());
  Field, "a field", |item| item.ident.as_ref().map_or_else(|| item.ty.span(), Ident::span);
  TypeParam, "a type parameter", |item| item.ident.span();
  LifetimeParam, "a lifetime", |item| item.lifetime.span();
  ConstParam, "a constant parameter", |item| item.ident.span();
  PatType, "an argument", |item| item.pat.span();
  ItemFn, "a function", |item| item.sig.ident.span(), of_fn(&item.sig);
  ImplItemFn, "a function", |item| item.sig.ident.span(), of_fn(&item.sig);
  TraitItemFn, "a function", |item| item.sig.ident.span(), of_fn(&item.sig);
  ItemTrait, "a trait", |item| item.ident.span(), len(item.generics.params.iter());
  ItemType, "a type alias", |item| item.ident.span(), len(item.generics.params.iter());
  ItemImpl, "an `impl`", |item| item.self_ty.span(), len(item.generics.params.iter());
  ItemMod, "a module", |item| item.ident.span();
  ItemConst, "a constant", |item| item.ident.span(), len(item.generics.params.iter());
  ItemStatic, "a static", |item| item.ident.span();
}

fn of_fn(sig: &Signature) -> u32 {
  len(sig.generics.params.iter()) + len(sig.inputs.iter())
}

impl Item for GenericParam {
  const WHAT: &'static str = "a parameter";

  fn attrs(&self) -> &[Attribute] {
    match self {
      Self::Lifetime(param) => &param.attrs,
      Self::Type(param) => &param.attrs,
      Self::Const(param) => &param.attrs,
    }
  }

  fn attrs_mut(&mut self) -> &mut Vec<Attribute> {
    match self {
      Self::Lifetime(param) => &mut param.attrs,
      Self::Type(param) => &mut param.attrs,
      Self::Const(param) => &mut param.attrs,
    }
  }

  fn name_span(&self) -> Span {
    match self {
      Self::Lifetime(param) => param.name_span(),
      Self::Type(param) => param.name_span(),
      Self::Const(param) => param.name_span(),
    }
  }
}

macro_rules! parts {
  ($($item:ident { $($part:ty: |$at:ident| $take:expr;)* })*) => {$($(
    impl Take<$item> for $part {
      fn take(at: &At<'_, $item>, _: &mut Cx) -> Option<Self> {
        let $at = at;
        Some($take)
      }
    }
  )*)*};
}

parts! {
  DeriveInput {
    Ident: |at| at.item.ident.clone();
    Visibility: |at| at.item.vis.clone();
    Generics: |at| at.item.generics.clone();
    Data: |at| at.item.data.clone();
  }
  Variant {
    Ident: |at| at.item.ident.clone();
    Option<Expr>: |at| at.item.discriminant.as_ref().map(|(_, value)| value.clone());
  }
  Field {
    Option<Ident>: |at| at.item.ident.clone();
    Member: |at| at.item.ident.clone().map_or_else(|| unnamed(at), Member::Named);
    Visibility: |at| at.item.vis.clone();
    Type: |at| at.item.ty.clone();
    Option<Expr>: |at| at.item.default.as_ref().map(|(_, value)| value.clone());
  }
  GenericParam {
    Ident: |at| match at.item {
      GenericParam::Lifetime(param) => param.lifetime.ident.clone(),
      GenericParam::Type(param) => param.ident.clone(),
      GenericParam::Const(param) => param.ident.clone(),
    };
  }
  TypeParam {
    Ident: |at| at.item.ident.clone();
    Vec<TypeParamBound>: |at| at.item.bounds.iter().cloned().collect();
    Option<Type>: |at| at.item.default.as_ref().map(|(_, ty)| ty.clone());
  }
  LifetimeParam {
    Lifetime: |at| at.item.lifetime.clone();
    Vec<Lifetime>: |at| at.item.bounds.iter().cloned().collect();
  }
  ConstParam {
    Ident: |at| at.item.ident.clone();
    Type: |at| at.item.ty.clone();
    Option<Expr>: |at| at.item.default.as_ref().map(|(_, value)| value.clone());
  }
  PatType {
    Option<Ident>: |at| match &*at.item.pat {
      Pat::Ident(pat) if pat.subpat.is_none() => Some(pat.ident.clone()),
      _ => None,
    };
    Pat: |at| (*at.item.pat).clone();
    Type: |at| (*at.item.ty).clone();
  }
  ItemTrait {
    Ident: |at| at.item.ident.clone();
    Visibility: |at| at.item.vis.clone();
    Generics: |at| at.item.generics.clone();
  }
  ItemType {
    Ident: |at| at.item.ident.clone();
    Visibility: |at| at.item.vis.clone();
    Generics: |at| at.item.generics.clone();
    Type: |at| (*at.item.ty).clone();
  }
  ItemImpl {
    Generics: |at| at.item.generics.clone();
    Type: |at| (*at.item.self_ty).clone();
  }
  ItemMod {
    Ident: |at| at.item.ident.clone();
    Visibility: |at| at.item.vis.clone();
  }
  ItemConst {
    Ident: |at| at.item.ident.clone();
    Visibility: |at| at.item.vis.clone();
    Generics: |at| at.item.generics.clone();
    Type: |at| (*at.item.ty).clone();
  }
  ItemStatic {
    Ident: |at| at.item.ident.clone();
    Visibility: |at| at.item.vis.clone();
    Type: |at| (*at.item.ty).clone();
  }
  ItemFn {
    Visibility: |at| at.item.vis.clone();
  }
  ImplItemFn {
    Visibility: |at| at.item.vis.clone();
  }
}

/// A field of a tuple, at its type.
fn unnamed(at: &At<'_, Field>) -> Member {
  Member::Unnamed(Index {
    index: u32::try_from(at.index).unwrap_or(u32::MAX),
    span: at.item.ty.span(),
  })
}

/// An item with parameters.
pub trait Generic: Item {
  fn params(&self) -> &Generics;
  fn params_mut(&mut self) -> &mut Generics;
}

macro_rules! generic {
  ($($ty:ident $($sig:ident)?;)*) => {$(
    impl Generic for $ty {
      fn params(&self) -> &Generics {
        &self$(.$sig)?.generics
      }

      fn params_mut(&mut self) -> &mut Generics {
        &mut self$(.$sig)?.generics
      }
    }
  )*};
}

generic! {
  DeriveInput;
  ItemTrait;
  ItemType;
  ItemImpl;
  ItemConst;
  ItemFn sig;
  ImplItemFn sig;
  TraitItemFn sig;
}

macro_rules! functions {
  ($($ty:ident)*) => {$(
    parts! {
      $ty {
        Ident: |at| at.item.sig.ident.clone();
        Generics: |at| at.item.sig.generics.clone();
        Signature: |at| at.item.sig.clone();
      }
    }

    /// The arguments, without `self`.
    impl<A: Take<PatType>> Take<$ty> for Vec<A> {
      fn take(at: &At<'_, $ty>, cx: &mut Cx) -> Option<Self> {
        let sig = &at.item.sig;
        let first = 1 + len(sig.generics.params.iter());
        let inputs = (first..).zip(&sig.inputs).filter_map(|(number, input)| match input {
          FnArg::Typed(input) => Some((number, input)),
          FnArg::Receiver(_) => None,
        });
        // All are read, also behind one that has a fault.
        let all = inputs.enumerate().map(|(index, (number, input))| {
          let at = at.element(input, index, number, cx);
          A::take(&at, cx)
        });
        all.collect::<Vec<_>>().into_iter().collect()
      }

      fn take_off(item: &mut $ty) {
        for input in &mut item.sig.inputs {
          if let FnArg::Typed(input) = input {
            A::take_off(input);
          }
        }
      }

      fn levels(all: &mut crate::item::Levels) {
        A::levels(all);
      }
    }
  )*};
}

functions!(ItemFn ImplItemFn TraitItemFn);

/// Whether an attribute is called so. `a::b` is such a name too.
pub(super) fn is_called(attr: &Attribute, name: &str) -> bool {
  let mut names = name.split("::");
  let mut there = attr.path().segments.iter();
  there.all(|one| names.next().is_some_and(|name| one.ident.unraw() == name))
    && names.next().is_none()
}
