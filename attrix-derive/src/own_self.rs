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

/// The macros whose arguments become code of another place, where `Self` is another type.
const QUOTES: [&str; 4] = [
  "quote",
  "quote_spanned",
  "parse_quote",
  "parse_quote_spanned",
];

/// The tokens with `name` for each `Self`, but for what a macro quotes.
pub fn in_tokens(tokens: TokenStream, name: &TokenStream) -> TokenStream {
  // The last ident, and the same with a `!` behind it.
  let (mut last, mut quotes) = (false, false);
  let one = |token| {
    let is_quoted = quotes && matches!(token, TokenTree::Group(_));
    quotes = last && matches!(&token, TokenTree::Punct(punct) if punct.as_char() == '!');
    last = matches!(&token, TokenTree::Ident(ident) if QUOTES.iter().any(|quote| ident == quote));
    match token {
      token if is_quoted => TokenStream::from(token),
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
    }
  };
  tokens.into_iter().flat_map(one).collect()
}
