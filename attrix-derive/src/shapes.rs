//! `shapes(struct(named), enum)`: the items that a macro is for.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{parenthesized, parse::ParseStream};

use crate::input::{self, Name};

/// Each list has the names of the constants in attrix.
#[derive(Default)]
pub struct Shapes {
  of_struct: Vec<&'static str>,
  of_enum: Vec<&'static str>,
  not_empty: bool,
  of_variant: Vec<&'static str>,
  subject: Option<String>,
  note: Option<String>,
}

fn style(word: &Name) -> Option<&'static str> {
  Some(match word.text.as_str() {
    "named" => "NAMED",
    "tuple" => "TUPLE",
    "newtype" => "NEWTYPE",
    "unit" => "UNIT",
    _ => return None,
  })
}

/// What may stand behind `struct` and `enum`.
fn styles(input: ParseStream<'_>, is_enum: bool) -> syn::Result<(Vec<&'static str>, bool)> {
  let (mut all, mut not_empty) = (Vec::new(), false);
  if input::is_open(input) {
    let content;
    parenthesized!(content in input);
    input::entries(&content, |word, _| match style(word) {
      Some(style) => {
        all.push(style);
        Ok(())
      }
      None if is_enum && word.text == "not_empty" => {
        not_empty = true;
        Ok(())
      }
      None if is_enum => Err(input::unknown(
        word,
        "`named`, `tuple`, `newtype`, `unit`, `not_empty`",
      )),
      None => Err(input::unknown(word, "`named`, `tuple`, `newtype`, `unit`")),
    })?;
  }
  if all.is_empty() {
    all.push("ALL");
  }
  Ok((all, not_empty))
}

pub fn read(input: ParseStream<'_>) -> syn::Result<Shapes> {
  let mut all = Shapes::default();
  let (mut of_struct, mut of_enum) = (None, None);
  let content;
  parenthesized!(content in input);
  input::entries(&content, |word, input| match word.text.as_str() {
    "struct" => input::once(&mut of_struct, word, styles(input, false)?),
    "enum" => input::once(&mut of_enum, word, styles(input, true)?),
    "subject" => input::once(&mut all.subject, word, input::value(input, input::text)?),
    "note" => input::once(&mut all.note, word, input::value(input, input::text)?),
    _ => match style(word) {
      Some(style) => {
        all.of_variant.push(style);
        Ok(())
      }
      None => Err(input::unknown(
        word,
        "`struct`, `enum`, `subject`, `note`, and of a variant `named`, `tuple`, `newtype`, `unit`",
      )),
    },
  })?;
  (all.of_struct, _) = of_struct.unwrap_or_default();
  (all.of_enum, all.not_empty) = of_enum.unwrap_or_default();
  let of_type = !(all.of_struct.is_empty() && all.of_enum.is_empty());
  if of_type == all.of_variant.is_empty() {
    return Ok(all);
  }
  let text = "`shapes` takes `struct` and `enum` for a type, as in `struct(named)`, and `named`, \
              `tuple`, `newtype` and `unit` for a variant";
  Err(syn::Error::new(content.span(), text))
}

impl Shapes {
  pub fn tokens(&self, p: &TokenStream) -> TokenStream {
    let set = |names: &[&str]| {
      let names = names
        .iter()
        .map(|name| proc_macro2::Ident::new(name, Span::call_site()));
      quote!(0 #(| #p::Shapes::#names)*)
    };
    let (of_struct, of_enum, of_variant) = (
      set(&self.of_struct),
      set(&self.of_enum),
      set(&self.of_variant),
    );
    let (not_empty, subject, note) = (
      self.not_empty,
      self.subject.as_deref().unwrap_or_default(),
      self.note.as_deref().unwrap_or_default(),
    );
    quote! {
      #p::Shapes {
        of_struct: #of_struct,
        of_enum: #of_enum,
        not_empty: #not_empty,
        of_variant: #of_variant,
        subject: #subject,
        note: #note,
      }
    }
  }
}
