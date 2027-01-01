//! Rules between words: one of several, and what the author says of them.

#![allow(dead_code)]

mod common;

use attrix::{Attrix, Each, Flag, Func, Switch};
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

#[derive(Attrix, Clone, Debug)]
struct Row {
  n: u8,
}

fn rows() -> Each<Row> {
  Each(vec![Row { n: 1 }, Row { n: 2 }])
}

#[derive(Attrix, Clone, Debug)]
struct Rows {
  #[attrix(default = "rows")]
  rows: Each<Row>,
  other: Flag,
  #[attrix(needs_one_of(rows, other))]
  run: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct Limited {
  enabled: Switch,
  #[attrix(default)]
  limit: u8,
  #[attrix(needs_one_of(enabled = true, limit))]
  run: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct OffAbove {
  #[attrix(flatten, fix(enabled = false))]
  limited: Limited,
}

#[derive(Attrix, Clone, Debug)]
struct HiddenAbove {
  other: Flag,
  #[attrix(flatten, hide(other))]
  rows: Rows,
}

#[test]
fn what_one_word_needs_is_written_whole() {
  let value = read::<Rows>("run, rows(n = 1), rows(n = 2)").expect("right");
  assert_eq!(
    write(&value).as_deref(),
    Ok("rows (n = 1) , rows (n = 2) , run")
  );
  let value = read::<Limited>("run, enabled = false, limit = 0").expect("right");
  assert_eq!(
    write(&value).as_deref(),
    Ok("enabled = false , limit = 0 , run")
  );
  let value = read::<Limited>("run, enabled, limit = 0").expect("right");
  assert_eq!(write(&value).as_deref(), Ok("enabled , run"));
  let value = read::<OffAbove>("run, limit = 0").expect("right");
  assert_eq!(write(&value).as_deref(), Ok("limit = 0 , run"));
  let value = read::<HiddenAbove>("run, other, rows(n = 1), rows(n = 2)").expect("right");
  let short = "other , rows (n = 1) , rows (n = 2) , run";
  assert_eq!(write(&value).as_deref(), Ok(short));
}

#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_item, on_list))]
struct Runs {
  #[attrix(needs_one_of(a, b))]
  run: Flag,
  #[attrix(only(on_item))]
  a: Flag,
  b: Flag,
}

/// Its `a` is not that of the group.
#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_item, on_list))]
struct Hides {
  a: Flag,
  #[attrix(flatten, hide(a))]
  runs: Runs,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_item, on_list))]
struct Elsewhere {
  #[attrix(only(on_list))]
  a: Flag,
  #[attrix(flatten)]
  runs: Runs,
}

#[test]
fn a_word_of_another_group_keeps_no_rule() {
  let wrong = |context, text| read_in::<Hides>(context, text).expect_err("wrong");
  assert_eq!(wrong("on_item", "run, a"), ["`run` needs `b`"]);
  assert!(read_in::<Hides>("on_item", "run, a, b").is_ok());
  assert!(read_in::<Elsewhere>("on_list", "run, a").is_err());
  assert!(read_in::<Elsewhere>("on_item", "run, a").is_ok());
}

#[derive(Attrix, Clone, Debug)]
struct Size {
  #[attrix(main, needs(unit), not_with(auto))]
  amount: Option<u8>,
  unit: Flag,
  auto: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct Sized {
  #[attrix(join)]
  size: Size,
}

#[derive(Attrix, Clone, Debug)]
struct Wide {
  #[attrix(flatten, rename(size = width))]
  sized: Sized,
}

#[test]
fn a_rule_names_the_word_that_is_written() {
  assert_eq!(faults::<Wide>("width = 5"), ["`width` needs `unit`"]);
  assert_eq!(
    faults::<Wide>("width(amount = 5)"),
    ["`amount` needs `unit`"]
  );
  assert_eq!(
    faults::<Wide>("width(auto, unit), width = 5"),
    ["`width` cannot stand beside `auto`"]
  );
}
