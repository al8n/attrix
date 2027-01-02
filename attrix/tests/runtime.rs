//! The `Runtime` kind: tokens, spans, path validation, and round-trip writing.
#![allow(dead_code)]

mod common;

use attrix::{Attrix, Flag, Runtime, syn};
use common::*;
use quote::{ToTokens, quote};
use syn::{parse_quote, parse_str};

#[derive(Attrix, Clone, Debug)]
struct WithRuntime {
  #[attrix(name = crate)]
  krate: Option<Runtime>,
  skip: Flag,
}

#[test]
fn runtime_tokens_root_debug_and_layers() {
  let krate = Runtime::new(parse_quote!(::demo));
  assert_eq!(
    quote!(#krate::Row).to_string(),
    ":: demo :: __private :: Row"
  );
  assert_eq!(krate.root().to_token_stream().to_string(), ":: demo");
  assert_eq!(format!("{krate:?}"), "Runtime(:: demo)");
  let cloned = krate.clone();
  assert_eq!(cloned.to_token_stream().to_string(), ":: demo :: __private");

  // A layer above hands its own path down as it is; each layer has its own `__private`.
  let layered = Runtime::new(parse_quote!(::outer::__private::demo));
  assert_eq!(
    quote!(#layered::Row).to_string(),
    ":: outer :: __private :: demo :: __private :: Row"
  );
  assert_eq!(
    layered.root().to_token_stream().to_string(),
    ":: outer :: __private :: demo"
  );
}

#[test]
fn runtime_at_moves_every_token_span() {
  let item: syn::ItemStruct = parse_str("struct S(TargetType);").expect("a struct");
  let target_span = match &item.fields {
    syn::Fields::Unnamed(fields) => syn::spanned::Spanned::span(&fields.unnamed[0].ty),
    _ => panic!("tuple struct"),
  };
  let krate = Runtime::new(parse_quote!(::demo::sub)).at(target_span);
  for token in krate.to_token_stream() {
    assert_eq!(token.span().source_text().as_deref(), Some("TargetType"));
  }
  for token in krate.root().to_token_stream() {
    assert_eq!(token.span().source_text().as_deref(), Some("TargetType"));
  }
}

#[test]
fn runtime_reads_bare_and_quoted_and_refuses_bad_paths() {
  for (text, expected) in [
    ("crate = ::demo", ":: demo"),
    ("crate = \"::demo\"", ":: demo"),
    ("crate = crate", "crate"),
    ("crate = \"crate::reexport\"", "crate :: reexport"),
    ("crate = self::reexport", "self :: reexport"),
    ("crate = super::super::demo", "super :: super :: demo"),
    ("crate = self::super::demo", "self :: super :: demo"),
    ("crate = api::r#type", "api :: r#type"),
    (
      "crate = \"::outer::__private::demo\"",
      ":: outer :: __private :: demo",
    ),
  ] {
    let parsed = read::<WithRuntime>(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let runtime = parsed.krate.as_ref().expect("crate was written");
    assert_eq!(runtime.root().to_token_stream().to_string(), expected);
    assert_eq!(
      quote!(#runtime::Row).to_string(),
      format!("{expected} :: __private :: Row")
    );
    let written = write(&parsed).expect("written");
    assert_eq!(written, format!("crate = {expected}"));
  }

  for bad in [
    "crate = \"api::crate\"",
    "crate = api::crate",
    "crate = ::crate",
    "crate = crate::crate",
    "crate = api::self",
    "crate = ::self",
    "crate = api::super",
    "crate = ::super",
    "crate = crate::super",
    "crate = Self::demo",
    "crate = api::fn",
    "crate = \"\"",
    "crate = \"api::demo extra\"",
  ] {
    let err = read::<WithRuntime>(bad);
    assert!(err.is_err(), "expected refusal for `{bad}`");
  }

  // A fault in the path and an unknown word beside it are both told.
  let both = faults::<WithRuntime>("crate = \"api::crate\", skpi");
  assert_eq!(both.len(), 2, "{both:?}");
  assert!(both[0].contains("`crate`"), "{both:?}");
  assert!(both[1].contains("unknown word `skpi`"), "{both:?}");
}
