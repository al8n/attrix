//! Several structs that read one item.

use attrix::{Attrix, Fields, Flag, Place, syn};
use quote::ToTokens;
use syn::{Attribute, DeriveInput, parse_quote};

/// What several macros have in common.
#[derive(Attrix)]
#[attrix(name = common, on = DeriveInput)]
struct Common {
  #[attrix(item)]
  fields: Fields<CommonField>,
  skip: Flag,
  krate: Option<syn::Path>,
}

#[derive(Attrix)]
#[attrix(name = common, on = syn::Field)]
struct CommonField {
  hide: Flag,
}

#[derive(Attrix)]
#[attrix(name = view, on = DeriveInput, no_runtime)]
struct Input {
  #[attrix(item)]
  at: Place,
  #[attrix(item)]
  common: Common,
  #[attrix(item)]
  fields: Fields<Field>,
  #[attrix(carry)]
  others: Vec<Attribute>,
  krate: syn::Path,
  get: Flag,
}

#[derive(Attrix)]
#[attrix(name = view, on = syn::Field)]
struct Field {
  get: Flag,
}

fn faults(item: &DeriveInput) -> Vec<String> {
  let error = Input::from_item(item).map(|_| ()).expect_err("it is wrong");
  let all = error.into_iter();
  all
    .map(|one| {
      let token = one.span().source_text().unwrap_or_default();
      format!("{token}: {one}")
    })
    .collect()
}

#[test]
fn each_has_its_own_attributes() {
  let item = parse_quote! {
    #[derive(Clone)]
    #[view(get, krate = a)]
    #[common(skip, krate = b)]
    struct S {
      #[view(get)]
      #[common(hide)]
      a: u8,
    }
  };
  let mut cx = attrix::Cx::default();
  let input = Input::read_item(&item, &mut cx).expect("right");
  assert!(input.get.0 && input.common.skip.0 && input.common.krate.is_some());
  assert!(input.krate.is_ident("a"));
  assert!(input.fields.all[0].get.0 && input.common.fields.all[0].hide.0);
  let others = input
    .others
    .iter()
    .map(|one| one.to_token_stream().to_string());
  assert!(others.eq(["# [derive (Clone)]"]));
  // The entries of the second are counted on.
  let places = cx.places(&input.at, &["krate"]);
  let paths: Vec<_> = places.iter().map(|place| place.path()).collect();
  assert_eq!(paths, [[1], [3]]);
}

#[test]
fn each_fault_has_its_token() {
  let item = syn::parse_str(
    "#[view(bad_a, krate = a)] #[common(bad_b)] struct S { #[view(bad_c)] #[common(bad_d)] x: u8 }",
  );
  let mut all = faults(&item.expect("an item"));
  for one in &mut all {
    one.truncate(one.find(" in ").unwrap_or(one.len()));
  }
  let all: Vec<_> = all.iter().map(String::as_str).collect();
  assert_eq!(
    all,
    [
      "bad_a: unknown word `bad_a`",
      "bad_b: unknown word `bad_b`",
      "bad_d: unknown word `bad_d`",
      "bad_c: unknown word `bad_c`",
    ]
  );
}

#[test]
fn a_word_that_another_has_refused_is_still_missing() {
  let item = syn::parse_str("#[common(krate(x))] struct S;");
  assert_eq!(faults(&item.expect("an item")).len(), 2);
}

#[test]
fn the_attributes_of_the_item_stay() {
  let mut item: DeriveInput = parse_quote! {
    #[view(krate = a)]
    #[common(skip)]
    struct S {
      #[view(get)]
      #[common(hide)]
      #[allow(b)]
      a: u8,
    }
  };
  Input::take_off(&mut item);
  let right: DeriveInput = parse_quote! {
    #[view(krate = a)]
    #[common(skip)]
    struct S {
      #[allow(b)]
      a: u8,
    }
  };
  assert_eq!(item, right);
}

#[derive(Attrix)]
#[attrix(name = view, on = DeriveInput, no_runtime)]
struct Args {
  #[attrix(item)]
  common: Common,
  #[attrix(carry)]
  others: Vec<Attribute>,
  skip: Flag,
}

fn others(args: &Args) -> Vec<String> {
  let all = args.others.iter();
  all.map(|one| one.to_token_stream().to_string()).collect()
}

#[test]
fn an_attribute_that_was_not_read_is_handed_on() {
  let mut item: DeriveInput = parse_quote! {
    #[view(skip)]
    #[::view(skip)]
    #[common(skip)]
    struct S {
      #[common(hide)]
      #[::common(hide)]
      a: u8,
    }
  };
  let args = Args::from_args(Default::default(), &item);
  let args = args.unwrap_or_else(|error| panic!("{error}"));
  assert!(!args.skip.0 && args.common.skip.0);
  assert_eq!(others(&args), ["# [view (skip)]", "# [:: view (skip)]"]);

  let args = Args::from_item(&item).unwrap_or_else(|error| panic!("{error}"));
  assert!(args.skip.0);
  assert_eq!(others(&args), ["# [:: view (skip)]"]);

  Args::take_off(&mut item);
  let there = item.to_token_stream().to_string();
  assert!(!there.contains("# [common (hide)]") && there.contains("# [:: common (hide)]"));
}
