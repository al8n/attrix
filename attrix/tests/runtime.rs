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

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = ::demo)]
struct RootWithRuntime {
  #[attrix(item)]
  ident: syn::Ident,
  #[attrix(item)]
  fields: attrix::Fields<PartField>,
  krate: Runtime,
  skip: Flag,
}

/// Part of `RootWithRuntime`: needs neither `runtime` nor `no_runtime`.
#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::Field)]
struct PartField {
  #[attrix(item)]
  ty: syn::Type,
  skip: Flag,
}

#[test]
fn root_with_runtime_field_defaults_and_reads_crate() {
  let item: syn::DeriveInput = parse_str("struct S { #[view(skip)] a: u8 }").expect("an item");
  let parsed = RootWithRuntime::from_item(&item).expect("right");
  assert_eq!(parsed.ident, "S");
  let krate = &parsed.krate;
  assert_eq!(
    quote!(#krate::Row).to_string(),
    ":: demo :: __private :: Row"
  );
  assert!(parsed.fields.all[0].skip.0);

  for (src, expected) in [
    ("#[view(crate = ::other)] struct S;", ":: other"),
    ("#[view(crate = \"::other\")] struct S;", ":: other"),
    ("#[view(crate = crate)] struct S;", "crate"),
    (
      "#[view(crate = \"::outer::__private::demo\")] struct S;",
      ":: outer :: __private :: demo",
    ),
  ] {
    let item: syn::DeriveInput = parse_str(src).expect("an item");
    let parsed = RootWithRuntime::from_item(&item).unwrap_or_else(|e| panic!("{src}: {e}"));
    let krate = &parsed.krate;
    assert_eq!(krate.root().to_token_stream().to_string(), expected);
    assert_eq!(
      quote!(#krate::Row).to_string(),
      format!("{expected} :: __private :: Row")
    );
  }

  let bad: syn::DeriveInput =
    parse_str("#[view(crate = \"api::crate\", skpi)] struct S;").expect("an item");
  let errors: Vec<_> = RootWithRuntime::from_item(&bad)
    .expect_err("wrong")
    .into_iter()
    .map(|e| e.to_string())
    .collect();
  assert_eq!(errors.len(), 2, "{errors:?}");
  assert!(errors[0].contains("`crate`"), "{errors:?}");
  assert!(errors[1].contains("unknown word `skpi`"), "{errors:?}");

  // `crate` on a field is told it belongs on a type.
  let on_field: syn::DeriveInput =
    parse_str("struct S { #[view(crate = ::other)] a: u8 }").expect("an item");
  let err = RootWithRuntime::from_item(&on_field)
    .expect_err("wrong")
    .to_string();
  assert_eq!(err, "`crate` is for a type");
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = "::demo", rename_all = "camelCase")]
struct RuntimeWithOptions {
  #[attrix(item)]
  ident: syn::Ident,
  #[attrix(was(old_crate))]
  my_runtime: Runtime,
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = ::demo)]
struct RuntimeExplicitName {
  #[attrix(item)]
  ident: syn::Ident,
  #[attrix(name = crate)]
  krate: Runtime,
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = ::demo)]
struct RuntimeOptional {
  #[attrix(item)]
  ident: syn::Ident,
  krate: Option<Runtime>,
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = ::demo)]
struct RuntimeGiven {
  #[attrix(item)]
  ident: syn::Ident,
  krate: attrix::Given<Runtime>,
}

#[test]
fn runtime_field_with_options_given_and_optional() {
  let item: syn::DeriveInput = parse_str("struct S;").expect("an item");
  let opts = RuntimeWithOptions::from_item(&item).expect("right");
  assert_eq!(
    opts.my_runtime.root().to_token_stream().to_string(),
    ":: demo"
  );

  let old: syn::DeriveInput = parse_str("#[view(old_crate = ::other)] struct S;").expect("an item");
  assert_eq!(
    RuntimeWithOptions::from_item(&old)
      .expect_err("wrong")
      .to_string(),
    "`old_crate` is now `crate`"
  );

  let explicit: syn::DeriveInput = parse_str("#[view(crate = ::alt)] struct S;").expect("an item");
  let parsed = RuntimeExplicitName::from_item(&explicit).expect("right");
  assert_eq!(parsed.krate.root().to_token_stream().to_string(), ":: alt");

  let omitted = RuntimeOptional::from_item(&item).expect("right");
  assert!(omitted.krate.is_none());
  let present = RuntimeOptional::from_item(&explicit).expect("right");
  assert_eq!(
    present
      .krate
      .expect("given")
      .root()
      .to_token_stream()
      .to_string(),
    ":: alt"
  );

  let given_default = RuntimeGiven::from_item(&item).expect("right");
  assert!(given_default.krate.place.is_none());
  assert_eq!(
    given_default
      .krate
      .value
      .root()
      .to_token_stream()
      .to_string(),
    ":: demo"
  );
  let given_set = RuntimeGiven::from_item(&explicit).expect("right");
  assert!(given_set.krate.place.is_some());
  assert_eq!(given_set.krate.word.source_text().as_deref(), Some("crate"));
  assert_eq!(
    given_set.krate.value.root().to_token_stream().to_string(),
    ":: alt"
  );
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = ::demo)]
struct RuntimeWithoutField {
  #[attrix(item)]
  ident: syn::Ident,
  skip: Flag,
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = ::demo)]
struct RuntimeOnlyNoWords {
  #[attrix(item)]
  ident: syn::Ident,
}

#[test]
fn runtime_without_field_still_takes_and_checks_crate() {
  let ok: syn::DeriveInput =
    parse_str("#[view(crate = ::other, skip)] struct S;").expect("an item");
  let parsed = RuntimeWithoutField::from_item(&ok).expect("right");
  assert!(parsed.skip.0);

  let bad: syn::DeriveInput =
    parse_str("#[view(crate = \"api::crate\", skpi)] struct S;").expect("an item");
  let errors: Vec<_> = RuntimeWithoutField::from_item(&bad)
    .expect_err("wrong")
    .into_iter()
    .map(|e| e.to_string())
    .collect();
  assert_eq!(errors.len(), 2, "{errors:?}");
  assert!(errors[0].contains("`crate`"), "{errors:?}");
  assert!(errors[1].contains("unknown word `skpi`"), "{errors:?}");

  let ok_only: syn::DeriveInput =
    parse_str("#[view(crate = \"::other\")] struct S;").expect("an item");
  assert_eq!(
    RuntimeOnlyNoWords::from_item(&ok_only)
      .expect("right")
      .ident,
    "S"
  );

  let bad_only: syn::DeriveInput =
    parse_str("#[view(crate = \"api::crate\")] struct S;").expect("an item");
  assert!(RuntimeOnlyNoWords::from_item(&bad_only).is_err());

  let twice: syn::DeriveInput =
    parse_str("#[view(crate = ::a, crate = ::b)] struct S;").expect("an item");
  assert_eq!(
    RuntimeOnlyNoWords::from_item(&twice)
      .expect_err("wrong")
      .to_string(),
    "`crate` is given twice"
  );
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::DeriveInput, no_runtime)]
struct OwnCrateWithoutRuntime {
  #[attrix(item)]
  ident: syn::Ident,
  #[attrix(name = crate)]
  krate: Option<syn::Ident>,
}

#[test]
fn crate_without_runtime_stays_authors_own_word() {
  let item: syn::DeriveInput = parse_str("#[view(crate = custom)] struct S;").expect("an item");
  let parsed = OwnCrateWithoutRuntime::from_item(&item).expect("right");
  assert_eq!(parsed.krate.expect("given"), "custom");
}

#[derive(Attrix, Debug)]
#[attrix(name = task, on = syn::ItemFn, runtime = ::demo)]
struct AttrMacroWithRuntime {
  #[attrix(item)]
  ident: syn::Ident,
  krate: Runtime,
}

#[test]
fn attribute_macro_with_runtime() {
  let item: syn::ItemFn = parse_str("fn run() {}").expect("a fn");
  let default =
    AttrMacroWithRuntime::from_args(proc_macro2::TokenStream::new(), &item).expect("right");
  assert_eq!(
    default.krate.root().to_token_stream().to_string(),
    ":: demo"
  );
  let custom =
    AttrMacroWithRuntime::from_args(parse_quote!(crate = "::alt"), &item).expect("right");
  assert_eq!(custom.krate.root().to_token_stream().to_string(), ":: alt");
}

#[test]
fn beside_private_checks_groups_leading_colons_and_layers() {
  use attrix::test::beside_private;

  let root: syn::Path = parse_quote!(::demo);
  let krate = Runtime::new(root.clone());

  // All paths through `__private`, plus unrelated paths, locals, fields, lifetimes, and strings.
  let clean = quote! {
    #[allow(dead_code)]
    impl<'demo, T: #krate::Trait> #krate::Row for S<T> {
      fn run(&self, demo: u8) -> #krate::Out {
        let _ = "demo::Row";
        let _ = other::demo::Row;
        let _ = self.demo;
        let _ = demo;
        use ::demo::__private::{A, B};
        #krate::Out::new()
      }
    }
  };
  assert!(beside_private(clean, &root).is_empty());

  // Finds leaks inside `()`, `{}`, `[]`, generics `<...>`, behind leading `::`, after keywords,
  // and without a leading `::`.
  let leaky = quote! {
    #[doc(alias = "ok")]
    impl<T: ::demo::Trait> ::demo::Marker for #krate::Wrap<::demo::Leak> {
      fn f(x: [demo::Item; 1], y: &dyn ::demo::DynTrait) -> ::demo::Out {
        if ::demo::flag() {
          let _ = ::demo::helper(demo::Arg);
          use ::demo::{Direct};
          use demo::*;
        }
        return ::demo::Out::new();
      }
    }
  };
  assert_eq!(
    beside_private(leaky, &root),
    [
      "::demo::Trait",
      "::demo::Marker",
      "::demo::Leak",
      "demo::Item",
      "::demo::DynTrait",
      "::demo::Out",
      "::demo::flag",
      "::demo::helper",
      "demo::Arg",
      "::demo",
      "demo",
      "::demo::Out::new",
    ]
  );

  // Path without leading `::` still catches `::demo::Row` behind a leading `::`.
  let bare_root: syn::Path = parse_quote!(demo);
  assert_eq!(
    beside_private(
      quote!(
        fn f() {
          let _ = ::demo::Row;
        }
      ),
      &bare_root
    ),
    ["::demo::Row"]
  );

  // Invisible `Delimiter::None` group is walked too.
  let invisible: proc_macro2::TokenStream = proc_macro2::TokenTree::Group(proc_macro2::Group::new(
    proc_macro2::Delimiter::None,
    quote!(::demo::Hidden),
  ))
  .into();
  assert_eq!(beside_private(invisible, &root), ["::demo::Hidden"]);

  // Layered runtime path: `::outer::__private::demo` expects `::outer::__private::demo::__private`.
  let layer_root: syn::Path = parse_quote!(::outer::__private::demo);
  let layer_krate = Runtime::new(layer_root.clone());
  let layer_tokens = quote! {
    fn f() {
      let _ = #layer_krate::Good;
      let _ = ::outer::__private::demo::Bad;
    }
  };
  assert_eq!(
    beside_private(layer_tokens, &layer_root),
    ["::outer::__private::demo::Bad"]
  );
}
