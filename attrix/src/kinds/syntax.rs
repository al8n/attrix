//! Types, names and the like, which mean the same with and without quotes, and expressions.

use quote::ToTokens;
use syn::{
  Expr, ExprArray, ExprClosure, ExprPath, ExprRange, Ident, Lifetime, Lit, LitBool, LitByte,
  LitByteStr, LitCStr, LitChar, LitFloat, LitInt, LitStr, Meta, Path, Token, Type, TypeArray,
  TypeFnPtr, TypeParamBound, TypePath, TypeReference, TypeTuple, Visibility, WhereClause,
  WherePredicate,
  parse::{Parse, ParseStream},
};

use crate::{
  kind,
  kinds::text::{no_suffix, whole},
};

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
kind!(
  WhereClause,
  |input| bare_or_quoted(input, WhereClause::parse),
  // Bare, it would take the next word as one of its bounds.
  |bounds| bounds.to_token_stream().to_string().to_token_stream()
);
kind!(
  TypeParamBound,
  |input| bare_or_quoted(input, TypeParamBound::parse),
  |bound| bound.to_token_stream()
);
kind!(
  Lifetime,
  |input| bare_or_quoted(input, Lifetime::parse),
  |lifetime| lifetime.to_token_stream()
);

macro_rules! types {
  ($($ty:ident)*) => {$(
    kind!($ty, |input| bare_or_quoted(input, $ty::parse), |ty| ty.to_token_stream());
  )*};
}

types!(TypeArray TypeFnPtr TypePath TypeReference TypeTuple);

// What is written is what is read: a string literal is a string literal. For a value or a function
// that stands in quotes as a path, take `Arg` or `Func`.
macro_rules! as_written {
  ($($ty:ident)*) => {$(
    kind!($ty, |input| input.parse(), |value| value.to_token_stream());
  )*};
}

as_written!(Expr ExprArray ExprClosure ExprPath ExprRange Meta);
as_written!(Lit LitBool LitFloat LitInt);

macro_rules! literals {
  ($($ty:ident)*) => {$(
    kind!(
      $ty,
      |input| {
        let lit: $ty = input.parse()?;
        no_suffix(lit.suffix(), lit.span()).map(|()| lit)
      },
      |lit| lit.to_token_stream()
    );
  )*};
}

literals!(LitByte LitByteStr LitCStr LitChar);
kind!(LitStr, |input| whole(input.parse()?), |text| text
  .to_token_stream());
