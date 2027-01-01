//! Rules between words: one of several, and what the author says of them.

#![allow(dead_code)]

mod common;

use attrix::{Attrix, Flag, Func, Switch};
use common::*;
use syn::Type;

#[derive(Attrix, Clone, Debug)]
struct Setter {
  into: Flag,
  #[attrix(name = try)]
  fallible: Switch,
  try_into: Flag,
  #[attrix(needs_one_of(try = true, try_into))]
  error: Option<Type>,
}

#[derive(Attrix, Clone, Debug)]
struct Short {
  #[attrix(flatten, hide(try), rename(try_into = convert))]
  setter: Setter,
}

#[derive(Attrix, Clone, Debug)]
struct Given {
  #[attrix(flatten, fix(try_into))]
  setter: Setter,
}

#[test]
fn a_word_that_needs_one_of_several() {
  for right in [
    "error = E, try",
    "try_into, error = E",
    "try, try_into, error = E",
  ] {
    assert!(read::<Setter>(right).is_ok());
  }
  for wrong in ["error = E, into", "error = E, try = false"] {
    assert_eq!(
      faults::<Setter>(wrong),
      ["`error` needs one of `try = true`, `try_into`"]
    );
  }
  assert_eq!(faults::<Short>("error = E"), ["`error` needs `convert`"]);
  assert!(read::<Given>("error = E").is_ok());
}

fn on() -> Flag {
  Flag(true)
}

#[derive(Attrix, Clone, Debug)]
struct Defaults {
  #[attrix(default = "on")]
  a: Flag,
  #[attrix(default = "on")]
  b: Flag,
  #[attrix(needs_one_of(a, b))]
  c: Flag,
}

#[test]
fn a_default_that_one_word_needs_is_written_once() {
  let value = read::<Defaults>("c, b").expect("right");
  assert_eq!(write(&value).as_deref(), Ok("a , c"));
}

#[derive(Attrix, Clone, Debug)]
struct Noted {
  #[attrix(name = type)]
  ty: Option<Type>,
  #[attrix(
    name = fn,
    needs(type, note = "the type that it returns"),
    not_with(default, note = "with a default nothing is absent")
  )]
  func: Option<Func>,
  default: Flag,
  #[attrix(needs(note, type))]
  plain: Flag,
  #[attrix(needs_one_of(type, default, note = "say one"))]
  note: Flag,
}

#[test]
fn what_the_author_says_of_a_rule() {
  let text = "`fn` needs `type`: the type that it returns";
  assert_eq!(faults::<Noted>("fn = f"), [text]);
  let text = "`default` cannot stand beside `fn`: with a default nothing is absent";
  assert_eq!(faults::<Noted>("type = T, fn = f, default"), [text]);
  let text = "`plain` needs `note`";
  assert_eq!(faults::<Noted>("plain, type = T"), [text]);
  let text = "`note` needs one of `type`, `default`: say one";
  assert_eq!(faults::<Noted>("note"), [text]);
}
