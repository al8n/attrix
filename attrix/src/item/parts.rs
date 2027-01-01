//! The parts that every item has.

use proc_macro2::Span;
use syn::{Attribute, Expr, ExprLit, Lit, Meta};

use crate::{
  cx::Cx,
  item::{At, Item, Take},
  place::Place,
};

impl<I: Item + Clone> Take<I> for I {
  fn take(at: &At<'_, I>, _: &mut Cx) -> Option<Self> {
    Some(at.item.clone())
  }
}

/// Nothing of it, for elements that are not read.
impl<I: Item> Take<I> for () {
  fn take(_: &At<'_, I>, _: &mut Cx) -> Option<Self> {
    Some(())
  }
}

/// For [`Cx::places`] and [`Cx::span`].
impl<I: Item> Take<I> for Place {
  fn take(at: &At<'_, I>, _: &mut Cx) -> Option<Self> {
    Some(at.place.clone())
  }
}

/// That of its name.
impl<I: Item> Take<I> for Span {
  fn take(at: &At<'_, I>, _: &mut Cx) -> Option<Self> {
    Some(at.item.name_span())
  }
}

/// The documentation of an item, line by line, each without the blank that stands behind `///`.
///
/// `#[doc(..)]` and `#[doc = include_str!(..)]` have no lines, and a `carry` beside it hands them on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Docs(pub Vec<String>);

impl<I: Item> Take<I> for Docs {
  fn take(at: &At<'_, I>, _: &mut Cx) -> Option<Self> {
    let all = at.item.attrs().iter().filter_map(text);
    let line = |line: &str| line.strip_prefix(' ').unwrap_or(line).to_owned();
    let lines = all.flat_map(|text| {
      let text = text.replace("\r\n", "\n");
      text.split('\n').map(line).collect::<Vec<_>>()
    });
    Some(Self(lines.collect()))
  }

  fn holds(attr: &Attribute) -> bool {
    text(attr).is_some()
  }
}

/// The text of a `#[doc = ".."]`.
fn text(attr: &Attribute) -> Option<String> {
  match &attr.meta {
    Meta::NameValue(meta) if meta.path.is_ident("doc") => match &meta.value {
      Expr::Lit(ExprLit {
        lit: Lit::Str(lit), ..
      }) => Some(lit.value()),
      _ => None,
    },
    _ => None,
  }
}
