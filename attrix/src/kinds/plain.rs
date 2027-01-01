//! The plain types of Rust.

use std::path::PathBuf;

use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, quote};
use syn::{Lit, LitBool, LitChar, Token, parse::ParseStream};

use crate::{
  kind,
  kinds::text::{Text, no_suffix},
};

// `x = true`. For a word that is on or off by standing there, take `Flag` or `Switch`.
kind!(
  bool,
  |input| input.parse().map(|lit: LitBool| lit.value),
  |value| value.to_token_stream()
);
kind!(
  char,
  |input| {
    let lit: LitChar = input.parse()?;
    no_suffix(lit.suffix(), lit.span()).map(|()| lit.value())
  },
  |value| value.to_token_stream()
);
// What `Text` reads, without its span.
kind!(
  String,
  |input| input.parse().map(|text: Text| text.value()),
  |text| text.to_token_stream()
);
kind!(
  PathBuf,
  |input| input.parse().map(|text: Text| text.value().into()),
  // A path that is no text has no written form.
  |path| path
    .to_str()
    .map_or_else(TokenStream::new, ToTokens::to_token_stream)
);

/// `name` is the type's.
fn float<T: std::str::FromStr>(input: ParseStream<'_>, name: &str) -> syn::Result<T> {
  let minus = input.parse::<Option<Token![-]>>()?.map_or("", |_| "-");
  let lit: Lit = input.parse()?;
  let (digits, suffix) = match &lit {
    Lit::Float(lit) => (lit.base10_digits(), lit.suffix()),
    Lit::Int(lit) => (lit.base10_digits(), lit.suffix()),
    _ => return Err(syn::Error::new(lit.span(), "expected a number")),
  };
  if !suffix.is_empty() && suffix != name {
    let text = format!(
      "`{}` is no `{name}`, or a comma is missing in it",
      lit.to_token_stream()
    );
    return Err(syn::Error::new(lit.span(), text));
  }
  format!("{minus}{digits}")
    .parse()
    .map_err(|_| syn::Error::new(lit.span(), format!("the number does not fit `{name}`")))
}

macro_rules! floats {
  ($($ty:ident $literal:ident)*) => {$(
    kind!($ty, |input| float(input, stringify!($ty)), |number| {
      // Infinity and what is no number have no literal.
      if !number.is_finite() {
        return TokenStream::new();
      }
      let literal = Literal::$literal(number.abs());
      match number.is_sign_negative() {
        true => quote!(-#literal),
        false => literal.to_token_stream(),
      }
    });
  )*};
}

floats!(f32 f32_unsuffixed f64 f64_unsuffixed);
