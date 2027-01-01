//! `Self`, which in the written code would be another type.

use proc_macro2::{Group, Ident, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::{DeriveInput, Generics};

/// The input with the type's own name for each `Self`.
pub fn named(input: DeriveInput) -> syn::Result<DeriveInput> {
  let name = name(&input.ident, &input.generics);
  syn::parse2(in_tokens(input.into_token_stream(), &name))
}

/// `Name::<A, B>`, which is right in a type and in an expression.
pub fn name(ident: &Ident, generics: &Generics) -> TokenStream {
  let (_, args, _) = generics.split_for_impl();
  let args = args.as_turbofish();
  quote!(#ident #args)
}

/// The tokens with `name` for each `Self`.
pub fn in_tokens(tokens: TokenStream, name: &TokenStream) -> TokenStream {
  let one = |token| match token {
    TokenTree::Ident(there) if there == "Self" => {
      let name = name.clone().into_iter().map(|mut token| {
        token.set_span(there.span());
        token
      });
      name.collect()
    }
    TokenTree::Group(group) => {
      let mut new = Group::new(group.delimiter(), in_tokens(group.stream(), name));
      new.set_span(group.span());
      TokenTree::from(new).into()
    }
    token => TokenStream::from(token),
  };
  tokens.into_iter().flat_map(one).collect()
}
