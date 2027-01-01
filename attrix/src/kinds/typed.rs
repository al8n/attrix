//! Names with their types.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{
  Ident, Token, Type,
  ext::IdentExt,
  parse::{Parse, ParseStream},
};

use crate::{kind, kinds::bare_or_quoted};

/// `word(id: u64, name: "&'static str")`: names with their types, as the arguments of a function
/// have them, in their order. A name that is there twice is refused.
#[derive(Clone)]
pub struct Typed(pub Vec<(Ident, Type)>);

by_tokens!(Typed, |all| write(all));

kind!(Typed(..), typed, |typed| write(&typed.0));

fn typed(input: ParseStream<'_>) -> syn::Result<Typed> {
  if input.is_empty() {
    let text = "expected a name and its type, as in `id: u64`";
    return Err(syn::Error::new(input.span(), text));
  }
  let mut all: Vec<(Ident, Type)> = Vec::new();
  while !input.is_empty() {
    let name = bare_or_quoted(input, Ident::parse)?;
    if all.iter().any(|(old, _)| old.unraw() == name.unraw()) {
      let text = format!("`{}` is given twice", name.unraw());
      return Err(syn::Error::new(name.span(), text));
    }
    input.parse::<Token![:]>()?;
    all.push((name, bare_or_quoted(input, Type::parse)?));
    if !input.is_empty() {
      input.parse::<Token![,]>()?;
    }
  }
  Ok(Typed(all))
}

fn write(all: &[(Ident, Type)]) -> TokenStream {
  let all = all.iter().map(|(name, ty)| quote!(#name: #ty));
  quote!(#(#all),*)
}
