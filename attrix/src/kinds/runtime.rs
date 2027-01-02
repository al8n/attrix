//! The path of the macro's runtime crate.

use std::fmt;

use proc_macro2::{Group, Ident, Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{
  Path, PathArguments,
  parse::{ParseStream, Parser},
  token,
};

use crate::{kind, kinds::bare_or_quoted};

/// The path of the macro's runtime crate, as written by the user or defaulted by `runtime = ..`.
///
/// [`ToTokens`] writes `<path>::__private`, so generated code goes through the crate's hidden
/// module by default. [`root`](Self::root) gives the bare path, and [`at`](Self::at) moves every
/// token's span to another place.
#[derive(Clone)]
pub struct Runtime {
  path: Path,
}

impl Runtime {
  /// Builds a runtime path by hand.
  pub fn new(path: Path) -> Self {
    Self { path }
  }

  /// The bare path of the runtime crate, without `::__private`.
  pub fn root(&self) -> &Path {
    &self.path
  }

  /// The same path with every token at `span`, so that a compiler error points at the user's code.
  pub fn at(&self, span: Span) -> Self {
    let mut path = self.path.clone();
    if let Some(colon) = &mut path.leading_colon {
      colon.spans = [span, span];
    }
    let mut has_args = false;
    for mut pair in path.segments.pairs_mut() {
      let segment = pair.value_mut();
      segment.ident.set_span(span);
      has_args |= !matches!(segment.arguments, PathArguments::None);
      if let Some(colon) = pair.punct_mut() {
        colon.spans = [span, span];
      }
    }
    if has_args {
      if let Ok(reparsed) = syn::parse2(respan(path.to_token_stream(), span)) {
        path = reparsed;
      }
    }
    Self { path }
  }
}

impl ToTokens for Runtime {
  fn to_tokens(&self, tokens: &mut TokenStream) {
    self.path.to_tokens(tokens);
    let span = self
      .path
      .segments
      .last()
      .map(|segment| segment.ident.span())
      .or_else(|| self.path.leading_colon.map(|colon| colon.spans[0]))
      .unwrap_or_else(Span::call_site);
    token::PathSep {
      spans: [span, span],
    }
    .to_tokens(tokens);
    Ident::new("__private", span).to_tokens(tokens);
  }
}

impl fmt::Debug for Runtime {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let path = self.path.to_token_stream();
    f.debug_tuple("Runtime")
      .field(&format_args!("{path}"))
      .finish()
  }
}

kind!(Runtime, parse_runtime, |runtime| runtime
  .path
  .to_token_stream());

/// Builds a [`Runtime`] from a path already checked by the derive.
pub fn runtime(path: &str) -> Runtime {
  let path = Path::parse_mod_style
    .parse_str(path)
    .expect("the derive checked the runtime path");
  Runtime::new(path)
}

fn parse_runtime(input: ParseStream<'_>) -> syn::Result<Runtime> {
  bare_or_quoted(input, parse_path).map(Runtime::new)
}

fn parse_path(input: ParseStream<'_>) -> syn::Result<Path> {
  let path = Path::parse_mod_style(input)?;
  validate_path(&path)?;
  Ok(path)
}

fn validate_path(path: &Path) -> syn::Result<()> {
  let leading = path.leading_colon.is_some();
  let mut super_ok = !leading;
  for (index, segment) in path.segments.iter().enumerate() {
    let raw = segment.ident.to_string();
    match raw.as_str() {
      "crate" | "self" => {
        if leading || index > 0 {
          return Err(syn::Error::new(
            segment.ident.span(),
            format!("`{raw}` can stand only at the start of a path"),
          ));
        }
        super_ok = raw == "self";
      }
      "super" => {
        if !super_ok {
          return Err(syn::Error::new(
            segment.ident.span(),
            "`super` can stand only at the start of a path",
          ));
        }
      }
      _ => {
        if syn::parse_str::<Ident>(&raw).is_err() {
          return Err(syn::Error::new(
            segment.ident.span(),
            format!("expected a module name, found keyword `{raw}`"),
          ));
        }
        super_ok = false;
      }
    }
  }
  Ok(())
}

fn respan(tokens: TokenStream, span: Span) -> TokenStream {
  tokens
    .into_iter()
    .map(|mut token| match token {
      TokenTree::Group(group) => {
        let mut inner = Group::new(group.delimiter(), respan(group.stream(), span));
        inner.set_span(span);
        TokenTree::Group(inner)
      }
      _ => {
        token.set_span(span);
        token
      }
    })
    .collect()
}
