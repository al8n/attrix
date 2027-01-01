//! Which structs, enums and variants a macro is for.

use proc_macro2::Span;
use syn::{Data, DeriveInput, Variant};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  item::{At, Item},
};

// How fields are written, as a set.
const NAMED: u8 = 1;
/// A tuple of no field, or of several.
const TUPLE: u8 = 2;
/// A tuple of one field.
const NEWTYPE: u8 = 4;
const UNIT: u8 = 8;
const ALL: u8 = NAMED | TUPLE | NEWTYPE | UNIT;

/// What `#[attrix(shapes(..))]` says.
#[derive(Clone, Copy, Debug)]
pub struct Shapes {
  /// The fields of a struct. Empty: no struct.
  pub of_struct: u8,
  /// The fields of each variant. Empty: no enum.
  pub of_enum: u8,
  /// An enum has to have a variant.
  pub not_empty: bool,
  /// Of a variant: its fields.
  pub of_variant: u8,
  /// What the texts begin with. Empty: the attribute.
  pub subject: &'static str,
  /// What the author says of it. Empty: nothing.
  pub note: &'static str,
}

impl Shapes {
  pub const NAMED: u8 = NAMED;
  pub const TUPLE: u8 = TUPLE | NEWTYPE;
  pub const NEWTYPE: u8 = NEWTYPE;
  pub const UNIT: u8 = UNIT;
  pub const ALL: u8 = ALL;

  /// None.
  pub const EMPTY: Self = Self {
    of_struct: 0,
    of_enum: 0,
    not_empty: false,
    of_variant: 0,
    subject: "",
    note: "",
  };
}

/// A shape that is not right: how many items behind the first it stands, and where.
pub struct Wrong {
  number: u32,
  at: Span,
  right: String,
  there: String,
}

/// An item that has a shape.
#[diagnostic::on_unimplemented(
  message = "`shapes` is for `DeriveInput` and for `Variant`",
  label = "this item has one shape"
)]
pub trait Shaped: Item {
  fn wrong(&self, shapes: &Shapes) -> Vec<Wrong>;
}

fn shape_of(fields: &syn::Fields) -> u8 {
  match fields {
    syn::Fields::Named(_) => NAMED,
    syn::Fields::Unnamed(fields) if fields.unnamed.len() == 1 => NEWTYPE,
    syn::Fields::Unnamed(_) => TUPLE,
    syn::Fields::Unit => UNIT,
  }
}

/// `a struct with named fields`, `a unit struct`
fn names(of: &str, shapes: u8) -> Vec<String> {
  if shapes == ALL {
    return vec![format!("a {of}")];
  }
  let tuple = match shapes & TUPLE {
    0 => format!("a tuple {of} of one field"),
    _ => format!("a tuple {of}"),
  };
  let all = [
    (NAMED, format!("a {of} with named fields")),
    (TUPLE | NEWTYPE, tuple),
    (UNIT, format!("a unit {of}")),
  ];
  let all = all.into_iter().filter(|(shape, _)| shapes & shape != 0);
  all.map(|(_, text)| text).collect()
}

/// What is there, where `right` would be right.
fn there(of: &str, fields: &syn::Fields, right: u8) -> String {
  match fields {
    _ if right == 0 => format!("a {of}"),
    syn::Fields::Named(_) => format!("a {of} with named fields"),
    syn::Fields::Unnamed(_) if right & NEWTYPE != 0 => {
      format!("one with {} fields", fields.len())
    }
    syn::Fields::Unnamed(_) => format!("a tuple {of}"),
    syn::Fields::Unit => format!("a unit {of}"),
  }
}

fn join(all: &[String]) -> String {
  all.join(" or ")
}

impl Shaped for Variant {
  fn wrong(&self, shapes: &Shapes) -> Vec<Wrong> {
    if shapes.of_variant & shape_of(&self.fields) != 0 {
      return Vec::new();
    }
    vec![Wrong {
      number: 0,
      at: self.ident.span(),
      right: join(&names("variant", shapes.of_variant)),
      there: there("variant", &self.fields, shapes.of_variant),
    }]
  }
}

impl Shaped for DeriveInput {
  fn wrong(&self, shapes: &Shapes) -> Vec<Wrong> {
    let one = |at: Span, right: String, there: String| {
      vec![Wrong {
        number: 0,
        at,
        right,
        there,
      }]
    };
    let mut right = match shapes.of_struct {
      0 => Vec::new(),
      shapes => names("struct", shapes),
    };
    if shapes.of_enum != 0 {
      right.push("an enum".to_owned());
    }
    match &self.data {
      Data::Struct(data) => {
        if shapes.of_struct & shape_of(&data.fields) != 0 {
          return Vec::new();
        }
        let there = there("struct", &data.fields, shapes.of_struct);
        one(self.ident.span(), join(&right), there)
      }
      Data::Union(data) => one(data.union_token.span, join(&right), "a union".to_owned()),
      Data::Enum(_) if shapes.of_enum == 0 => {
        one(self.ident.span(), join(&right), "an enum".to_owned())
      }
      Data::Enum(data) if data.variants.is_empty() && shapes.not_empty => one(
        self.ident.span(),
        "an enum with variants".to_owned(),
        "one without any".to_owned(),
      ),
      Data::Enum(data) => {
        let shapes = Shapes {
          of_variant: shapes.of_enum,
          ..*shapes
        };
        let mut number = 1 + self.generics.params.iter().map(Item::count).sum::<u32>();
        let wrong = data.variants.iter().flat_map(|variant| {
          let here = number;
          number += variant.count();
          let wrong = variant.wrong(&shapes).into_iter();
          wrong.map(move |wrong| Wrong {
            number: here,
            ..wrong
          })
        });
        wrong.collect()
      }
    }
  }
}

/// Whether the item is one whose elements are to be read. If the macro is not for it, or not for one of
/// its variants, there are faults.
pub fn shape<I: Shaped>(at: &At<'_, I>, shapes: &Shapes, cx: &mut Cx) -> bool {
  let wrong = at.item.wrong(shapes);
  let reads_on = wrong.iter().all(|wrong| wrong.number != 0);
  for wrong in wrong {
    cx.noted(shapes.note, |cx| {
      let number = at.place.item() + wrong.number;
      fault(
        at,
        number,
        shapes.subject,
        wrong.at,
        wrong.right,
        wrong.there,
        cx,
      );
    });
  }
  reads_on
}

fn fault<I>(
  at: &At<'_, I>,
  number: u32,
  subject: &str,
  near: Span,
  right: String,
  there: String,
  cx: &mut Cx,
) {
  let of = match subject {
    "" if at.name.is_empty() => "this".to_owned(),
    "" => format!("`#[{}]`", at.name),
    subject => subject.to_owned(),
  };
  let place = crate::place::Place::new(number, Vec::new());
  let kind = Kind::Shape { of, right, there };
  cx.fault_near(&place, Part::Word, kind, Some(near));
}

/// A part that the item does not have.
pub(super) fn refuse<T>(at: &At<'_, DeriveInput>, right: &str, cx: &mut Cx) -> Option<T> {
  let (near, there) = match &at.item.data {
    Data::Struct(_) => (at.item.ident.span(), "a struct"),
    Data::Enum(_) => (at.item.ident.span(), "an enum"),
    Data::Union(data) => (data.union_token.span, "a union"),
  };
  let (right, there) = (right.to_owned(), there.to_owned());
  fault(at, at.place.item(), "", near, right, there, cx);
  None
}
