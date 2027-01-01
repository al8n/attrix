//! Types, names and the like, which mean the same with and without quotes.

use quote::ToTokens;
use syn::{
  Ident, LitStr, Path, Token, Type, Visibility, WherePredicate,
  parse::{Parse, ParseStream},
};

use crate::{kind, kinds::text::whole};

/// Reads with `read`, from the input or from the string literal that stands there.
///
/// For a kind whose value means the same with and without quotes, and never is a string itself.
///
/// # Errors
///
/// Those of `read`. Inside of quotes they stand at the literal.
pub fn bare_or_quoted<T>(
  input: ParseStream<'_>,
  read: fn(ParseStream<'_>) -> syn::Result<T>,
) -> syn::Result<T> {
  if input.peek(LitStr) {
    whole(input.parse()?)?.parse_with(read)
  } else {
    read(input)
  }
}

fn visibility(input: ParseStream<'_>) -> syn::Result<Visibility> {
  if input.peek(Token![pub]) {
    input.parse()
  } else {
    Err(input.error("expected a visibility such as `pub` or `pub(crate)`"))
  }
}

kind!(Type, |input| bare_or_quoted(input, Type::parse), |ty| ty
  .to_token_stream());
// The path of a module or of an item, without arguments.
kind!(
  Path,
  |input| bare_or_quoted(input, Path::parse_mod_style),
  |path| path.to_token_stream()
);
kind!(
  Ident,
  |input| bare_or_quoted(input, Ident::parse),
  |ident| ident.to_token_stream()
);
// The inherited one has no tokens: it is the value of a word that is not written, and `pub(self)` is
// another one.
kind!(
  @impl Visibility,
  EQ,
  |input| bare_or_quoted(input, visibility),
  |name, tokens, out, _| {
    if !tokens.is_empty() {
      out.eq(name, tokens);
    }
  },
  |vis| vis.to_token_stream()
);
kind!(
  WherePredicate,
  |input| bare_or_quoted(input, WherePredicate::parse),
  |bound| bound.to_token_stream()
);
