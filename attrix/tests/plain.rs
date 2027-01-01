//! The plain kinds: each reads what it writes.
#![allow(dead_code)]

mod common;

use std::{
  collections::{BTreeSet, HashSet},
  path::PathBuf,
  rc::Rc,
  sync::Arc,
};

use attrix::{Attrix, Flag, List, Value, syn};
use common::*;

fn same<V: Value>(text: &str) {
  let value = read::<One<V>>(text).unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
  assert_eq!(write(&value).as_deref(), Ok(text));
}

fn wrong<V: Value>(text: &str, fault: &str) {
  assert_eq!(faults::<One<V>>(text), [fault]);
}

#[test]
fn of_rust() {
  same::<bool>("v = true");
  same::<bool>("v = false");
  wrong::<bool>("v", "write `v = ..`");
  same::<char>("v = 'x'");
  same::<String>("v = \"two words\"");
  same::<PathBuf>("v = \"a/b.rs\"");
  same::<Option<bool>>("v = false");
}

#[test]
fn floats() {
  same::<f64>("v = 1.5");
  same::<f64>("v = - 1.5");
  same::<f32>("v = 0.1");
  assert_eq!(read::<One<f64>>("v = 2").expect("right").0, 2.0);
  assert_eq!(read::<One<f32>>("v = 2f32").expect("right").0, 2.0);
  wrong::<f32>(
    "v = 1.5f64",
    "`1.5f64` is no `f32`, or a comma is missing in it",
  );
  wrong::<f64>("v = \"1\"", "expected a number");
  assert_eq!(
    write(&One(f64::NAN)),
    Err(vec!["the value of `v` cannot be written".to_owned()])
  );
}

#[test]
fn of_syn() {
  same::<syn::Expr>("v = a + 1");
  same::<syn::Expr>("v = \"text\"");
  same::<syn::ExprRange>("v = 1 ..= 3");
  same::<syn::ExprArray>("v = [1 , 2]");
  same::<syn::ExprClosure>("v = | a , b | a");
  same::<syn::ExprPath>("v = a :: b");
  same::<syn::Meta>("v = a (b)");
  same::<syn::Lit>("v = b'x'");
  same::<syn::LitStr>("v = \"x\"");
  same::<syn::LitInt>("v = 1u8");
  same::<syn::Lifetime>("v = 'a");
  same::<syn::TypeParamBound>("v = Clone");
  same::<syn::TypeTuple>("v = (u8 , u8)");
  same::<syn::TypeReference>("v = & 'a str");
  // Without the quotes, `w` would be one of the bounds.
  let bounds = read::<Two<syn::WhereClause>>("v = \"where T: Clone\", w").expect("right");
  let text = "v = \"where T : Clone\" , w";
  assert_eq!(write(&bounds).as_deref(), Ok(text));
  assert!(read::<Two<syn::WhereClause>>(text).is_ok());
  let quoted = read::<One<syn::WhereClause>>("v = \"where T: Clone\"").expect("right");
  assert_eq!(write(&quoted).as_deref(), Ok("v = \"where T : Clone\""));
}

#[test]
fn sets() {
  same::<BTreeSet<u8>>("v (1 , 2)");
  let set = read::<One<HashSet<u8>>>("v(3, 1), v = 2").expect("right");
  assert_eq!(write(&set).as_deref(), Ok("v (1 , 2 , 3)"));
  wrong::<BTreeSet<u8>>("v(1, 1)", "`1` is given twice");
  assert!(read::<One<HashSet<u8>>>("").expect("right").0.is_empty());
}

#[derive(Attrix, Clone, Debug)]
struct Inner {
  skip: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct Shared {
  #[attrix(flatten)]
  inner: Arc<Inner>,
  ids: Rc<List<u8>>,
}

#[test]
fn shared_values() {
  let shared = read::<Shared>("skip, ids(1, 2)").expect("right");
  assert!(shared.inner.skip.0);
  assert_eq!(write(&shared).as_deref(), Ok("ids (1 , 2) , skip"));
}

#[derive(Attrix, Clone, Debug)]
struct Point {
  #[attrix(main)]
  x: u8,
  #[attrix(default)]
  y: u8,
}

// Two values of which one has no short form are not the same.
#[test]
fn a_list_of_groups() {
  let list = read::<One<List<Point>>>("v(1, 2)").expect("right");
  assert_eq!(write(&list).as_deref(), Ok("v (1 , 2)"));
}

#[test]
fn a_character_with_a_suffix_lacks_a_comma() {
  let missing = ["a comma is missing before `w`"];
  assert_eq!(faults::<Two<char>>("v = ':'w"), missing);
  assert_eq!(faults::<Two<syn::LitChar>>("v = ':'w"), missing);
  assert_eq!(faults::<Two<syn::LitByteStr>>("v = b\"a\"w"), missing);
}
