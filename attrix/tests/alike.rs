//! What is said of a word that stands at a wrong level, and of names that the author asks for.
#![allow(dead_code)]

mod common;

use attrix::{Attrix, Flag, List, nearest};
use common::*;

#[derive(Attrix, Clone, Debug)]
struct View {
  vis: Flag,
  name: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct Top {
  skip: Flag,
  view: Option<View>,
  set: Option<View>,
  #[attrix(flatten, rename(vis = shown), hide(name))]
  flat: View,
  tree: Option<Box<Top>>,
  ids: List<u8>,
}

#[derive(Attrix, Clone, Debug)]
struct One2 {
  view: Option<View>,
}

#[test]
fn one_level_down() {
  assert_eq!(faults::<One2>("vis"), ["`vis` stands in `view(..)`"]);
  assert_eq!(
    faults::<Top>("vis = 3"),
    ["`vis` stands in `view(..)` or `set(..)`"]
  );
}

#[test]
fn one_level_up() {
  assert_eq!(
    faults::<Top>("view(skip)"),
    ["`skip` stands beside `view(..)`, and not in it"]
  );
  assert_eq!(
    faults::<Top>("view(shown)"),
    ["`shown` stands beside `view(..)`, and not in it"]
  );
  assert_eq!(
    faults::<Top>("view(view)"),
    ["unknown word `view` in `#[x(view(..))]`; it takes `vis`, `name`"]
  );
}

#[test]
fn a_misspelled_word_of_this_level_is_still_found() {
  assert_eq!(
    faults::<Top>("view(nmae)"),
    ["unknown word `nmae` in `#[x(view(..))]`, did you mean `name`?"]
  );
}

#[test]
fn names_of_the_author() {
  let fields = ["id", "email", "project_id"];
  assert_eq!(nearest("emial", fields), Some("email"));
  assert_eq!(nearest("projectid", fields), Some("project_id"));
  assert_eq!(nearest("owner", fields), None);
}

#[test]
fn both_crates_have_the_same_file() {
  let here = concat!(env!("CARGO_MANIFEST_DIR"), "/src/alike.rs");
  let there = concat!(env!("CARGO_MANIFEST_DIR"), "/../attrix-derive/src/alike.rs");
  // A published crate stands alone.
  if let (Ok(here), Ok(there)) = (std::fs::read(here), std::fs::read(there)) {
    assert!(here == there, "one of them was changed alone");
  }
}
