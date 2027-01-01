//! Entries of one word that are read as one, and the contexts of the group in a word.

#![allow(dead_code)]

mod common;

use attrix::{Attrix, Cx, Each, Flag, Given, List, Place, Switch};
use common::*;
use syn::Ident;

#[derive(Attrix, Clone, Debug)]
struct Inside {
  loud: Flag,
  list: Option<Loud>,
}

#[derive(Attrix, Clone, Debug)]
struct Loud {
  loud: Flag,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(key = name)]
struct Getter {
  name: Option<Ident>,
  by: Option<Ident>,
  #[attrix(name = const, needs(by))]
  constant: Switch,
}

#[derive(Attrix, Clone, Debug)]
struct Joined {
  #[attrix(join)]
  get: Each<Getter>,
  #[attrix(join)]
  optional: Option<Inside>,
  #[attrix(join)]
  needed: Box<Required>,
}

#[derive(Attrix, Clone, Debug)]
struct Required {
  #[attrix(default)]
  ids: List<u32>,
  ty: Ident,
}

#[test]
fn entries_that_are_one() {
  for (text, short) in [
    ("get(by = copy), get(const)", "get (by = copy , const)"),
    ("get, get(const), get(by = copy)", "get (by = copy , const)"),
    (
      "get(const), get(by = a, name = b), get(name = c), get(by = copy)",
      "get (by = copy , const) , get (name = b , by = a) , get (name = c)",
    ),
    ("optional, optional(list(loud))", "optional (list (loud))"),
    (
      "optional(loud), get, optional(list)",
      "get , optional (loud , list)",
    ),
  ] {
    let all = format!("{text}, needed(ids = 1), needed(ty = T, ids(2, 3))");
    let all = read::<Joined>(&all).unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
    let short = format!("{short} , needed (ids (1 , 2 , 3) , ty = T)");
    assert_eq!(write(&all).as_deref(), Ok(&*short));
  }
}

#[test]
fn what_entries_that_are_one_do_not_have() {
  let marked = marked::<Joined>(
    "#[x(needed(ty = A), get(by = a))] #[x(get(by = b), needed(ty = ), needed(tz = B), get(const, name = n))]",
  );
  let marked: Vec<_> = marked
    .iter()
    .map(|(text, at, _)| (&**text, &**at))
    .collect();
  assert_eq!(
    marked,
    [
      ("`by` is given twice", "by"),
      ("`ty =` has no value", "ty"),
      (
        "unknown word `tz` in `#[x(needed(..))]`, did you mean `ty`?",
        "tz"
      ),
      ("`const` needs `by`", "const"),
    ]
  );
  // A word that was refused in a later entry is not missing too.
  assert_eq!(
    faults::<Joined>("needed(ids = 1), needed(ty = )"),
    ["`ty =` has no value"]
  );
  assert_eq!(
    faults::<Joined>("needed(ids = 1), needed(ids = 2)"),
    ["`ty` is missing in `#[x(needed(..))]`"]
  );
  let one = || Getter {
    name: None,
    by: None,
    constant: Switch(None),
  };
  let mut value = read::<Joined>("needed(ty = A)").expect("right");
  value.get = Each(vec![one(), one()]);
  assert_eq!(write(&value), Err(vec!["`get` is given twice".to_owned()]));
}

#[test]
fn both_places_of_a_word_that_is_given_twice() {
  let mut cx = Cx::default();
  let tokens = "needed(ty = A), get(by = a), get(by = b)"
    .parse()
    .expect("tokens");
  let at = proc_macro2::Span::call_site();
  attrix::read_group::<Joined>("x", at, tokens, &mut cx);
  let first = cx.faults()[0].first().expect("there are two").to_string();
  assert_eq!(
    (first, cx.faults()[0].place().to_string()),
    ("0/1.0".into(), "0/2.0".into())
  );
  let errors: Vec<_> = cx
    .error()
    .expect("wrong")
    .into_iter()
    .map(|one| one.to_string())
    .collect();
  assert_eq!(errors, ["`by` is given twice", "it is given here first"]);
}

#[derive(Attrix, Clone, Debug)]
struct Placed {
  #[attrix(join)]
  get: Each<Given<Getter>>,
  #[attrix(join)]
  needed: Option<Given<Required>>,
  ids: Given<List<u32>>,
  #[attrix(flatten)]
  flat: Given<Inside>,
}

#[test]
fn the_places_of_entries_that_are_one() {
  let source = "get(by = a), ids = 1, get(name = b), needed(ty = A), list, get(const), ids(2), needed(ids = 1)";
  let mut cx = Cx::default();
  let at = proc_macro2::Span::call_site();
  let tokens = source.parse().expect("tokens");
  let all = attrix::read_group::<Placed>("x", at, tokens, &mut cx).expect("right");
  let text = |places: Vec<&Place>| -> Vec<_> { places.iter().map(ToString::to_string).collect() };
  let [joined, named] = &all.get.0[..] else {
    panic!("two entries");
  };
  assert_eq!(text(joined.places().collect()), ["0/0", "0/5"]);
  assert_eq!(text(named.places().collect()), ["0/2"]);
  let constant = joined.places().flat_map(|at| cx.places(at, &["const"]));
  assert_eq!(text(constant.collect()), ["0/5.0"]);
  let needed = all.needed.expect("written");
  assert_eq!(text(needed.places().collect()), ["0/3", "0/7"]);
  assert_eq!(text(all.ids.places().collect()), ["0/1", "0/6"]);
  assert_eq!(text(all.flat.places().collect()), ["0/4"]);
}

#[derive(Attrix, Clone, Debug)]
struct Entry {
  #[attrix(only(on_item))]
  named: Option<Ident>,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_item = "one item", on_list = "the whole list"))]
struct Called {
  #[attrix(only(on_item))]
  named: Option<Ident>,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_item = "any item", on_list = "the whole list"))]
struct Flat {
  #[attrix(only(on_item))]
  flat: Flag,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(name = x, contexts(on_item = "an item", on_list = "a list"))]
struct Outer {
  entry: Option<Entry>,
  each: Each<Entry>,
  #[attrix(flatten)]
  flat: Option<Flat>,
  #[attrix(allow_same)]
  get: Each<Getter>,
  called: Option<Called>,
  #[attrix(only(on_item))]
  last: Flag,
}

#[test]
fn a_nested_group_has_the_contexts_of_its_word() {
  let text = "entry(named = a), each(named = b), called(named = c), last, flat, get(name = a), get(name = a)";
  let read = |context| {
    let mut cx = Cx::new(context);
    let at = proc_macro2::Span::call_site();
    attrix::read_group::<Outer>("x", at, text.parse().expect("tokens"), &mut cx);
    let texts: Vec<_> = cx.faults().iter().map(ToString::to_string).collect();
    texts
  };
  assert!(read("on_item").is_empty());
  let only = |word: &str, at: &str| format!("`{word}` is for {at}");
  assert_eq!(
    read("on_list"),
    [
      only("named", "an item"),
      only("named", "an item"),
      only("named", "one item"),
      only("last", "an item"),
      only("flat", "any item"),
    ]
  );
}

#[test]
fn the_places_of_a_word() {
  let source =
    "get(by = a), optional(list(loud)), get(name = b, by = c), optional(loud), needed(ty = T)";
  let mut cx = Cx::default();
  let at = proc_macro2::Span::call_site();
  let tokens = source.parse().expect("tokens");
  attrix::read_group::<Joined>("x", at, tokens, &mut cx).expect("right");
  let places = |words: &[&str]| {
    let places = cx.places(&Place::new(0, vec![]), words).into_iter();
    places.map(ToString::to_string).collect::<Vec<_>>()
  };
  assert_eq!(places(&["get"]), ["0/0", "0/2"]);
  assert_eq!(places(&["get", "by"]), ["0/0.0", "0/2.1"]);
  assert_eq!(places(&["optional", "list", "loud"]), ["0/1.0.0"]);
  assert_eq!(places(&["optional", "loud"]), ["0/3.0"]);
  assert!(places(&["by"]).is_empty() && cx.places(&Place::new(1, vec![]), &["get"]).is_empty());
}
