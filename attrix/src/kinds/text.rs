//! Text.

use proc_macro2::{Span, TokenStream};
use quote::ToTokens;
use syn::LitStr;

use crate::kind;

/// A string literal, as text.
///
/// For a word whose value is text by nature, such as a name or a message. Say so in the word's
/// docs, since in quotes any other word takes a path. A `String` reads the same and has no span.
#[derive(Clone)]
pub struct Text(LitStr);

impl Text {
  /// A text that nobody wrote.
  pub fn new(text: &str) -> Self {
    Self(LitStr::new(text, Span::call_site()))
  }

  /// What is in the quotes.
  pub fn value(&self) -> String {
    self.0.value()
  }

  /// Where it stands.
  pub fn span(&self) -> Span {
    self.0.span()
  }
}

impl ToTokens for Text {
  fn to_tokens(&self, tokens: &mut TokenStream) {
    self.0.to_tokens(tokens);
  }
}

impl std::fmt::Debug for Text {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_tuple("Text").field(&self.value()).finish()
  }
}

impl syn::parse::Parse for Text {
  fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Self> {
    whole(input.parse()?).map(Self)
  }
}

kind!(Text, |input| input.parse(), |text| text.to_token_stream());

pub(crate) fn whole(lit: LitStr) -> syn::Result<LitStr> {
  no_suffix(lit.suffix(), lit.span()).map(|()| lit)
}

/// `"copy"const` is one literal to the compiler, with a suffix.
pub(crate) fn no_suffix(suffix: &str, at: Span) -> syn::Result<()> {
  if suffix.is_empty() {
    return Ok(());
  }
  let text = format!("a comma is missing before `{suffix}`");
  Err(syn::Error::new(at, text))
}
