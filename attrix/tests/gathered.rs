//! Bounds, attributes, typed names and names of a table's words.
#![allow(dead_code)]

mod common;

use attrix::{Attrix, Attrs, Bounds, Cx, Flag, Given, Place, Typed, WordsOf};
use common::*;
use quote::ToTokens;

#[derive(Attrix, Clone, Debug)]
struct Code {
  bound: Bounds,
  attrs: Attrs,
  args: Option<Typed>,
}

#[test]
fn what_the_written_code_takes_over() {
  for (text, short) in [
    (
      "bound = T: Copy + Into<Vec<u8>>",
      "bound = T : Copy + Into < Vec < u8 > >",
    ),
    ("bound = \"T: Copy, 'a: 'b,\"", "bound (T : Copy , 'a : 'b)"),
    (
      "bound(T: Copy, \"U: A, V: B\"), bound = T: Copy",
      "bound (T : Copy , U : A , V : B , T : Copy)",
    ),
    (
      "attrs(inline, serde(skip), doc = \"a\")",
      "attrs (inline , serde (skip) , doc = \"a\")",
    ),
    ("attrs(inline), attrs(inline)", "attrs (inline , inline)"),
    ("attrs(inline)", "attrs (inline)"),
    (
      "args(id: u64, \"name\": \"Map<A, B>\", r#type: &'static str)",
      "args (id : u64 , name : Map < A , B > , r#type : & 'static str)",
    ),
  ] {
    let code = read::<Code>(text).unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
    assert_eq!(write(&code).as_deref(), Ok(short));
  }
  let code = read::<Code>("attrs(serde(skip))").expect("right");
  let attr = code.attrs.0[0].to_token_stream().to_string();
  assert_eq!(attr, "# [serde (skip)]");
}

#[test]
fn what_it_does_not_take() {
  for (text, fault) in [
    ("bound = \"\"", "expected a bound such as `T: Copy`"),
    ("bound()", "`bound()` names nothing"),
    ("attrs()", "`attrs()` names nothing"),
    ("attrs = inline", "write `attrs(..)`"),
    ("args()", "expected a name and its type, as in `id: u64`"),
    ("args(a: u8, b: u8, a: u8)", "`a` is given twice"),
    ("args(a)", "expected `:`"),
  ] {
    assert_eq!(faults::<Code>(text), [fault], "{text}");
  }
}

#[derive(Attrix, Clone, Debug)]
struct Lists {
  len: Flag,
  #[attrix(was(nth))]
  at: Flag,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_type = "a type", on_field = "a field"))]
struct Words {
  get: Flag,
  #[attrix(name = mut)]
  get_mut: Flag,
  list: Option<Lists>,
  #[attrix(only(on_type))]
  new: Flag,
  skip: WordsOf<Words>,
  #[attrix(no_alone, no_eq)]
  hide: Given<WordsOf<Lists>>,
}

fn skipped(text: &str) -> Words {
  read_in::<Words>("on_type", text).unwrap_or_else(|faults| panic!("{text}: {faults:?}"))
}

#[test]
fn words_of_a_group() {
  let words = skipped("skip(get, list(len)), skip(list(at), \"mut\", new)");
  let has = |word: &[&str]| words.skip.has(word);
  assert!(has(&["get"]) && has(&["list", "len"]) && has(&["mut"]));
  assert!(!has(&["list"]) && !has(&["skip"]) && !has(&["list", "other"]));
  let short = "skip (get , list (len , at) , mut , new)";
  assert_eq!(write_in("on_type", &words).as_deref(), Ok(short));
  assert!(skipped("skip(list)").skip.has(&["list", "len"]));
  assert!(skipped("skip").skip.has(&["get"]) && !skipped("").skip.has(&["get"]));
  for text in [
    "skip",
    "skip = get",
    "skip = list (len)",
    "skip , skip = get",
    "hide (len)",
  ] {
    assert_eq!(write_in("on_type", &skipped(text)).as_deref(), Ok(text));
  }
}

#[test]
fn words_that_a_group_has_not() {
  let long = "unknown word `gett` in `#[x(skip(..))]`, did you mean `get`?";
  for (text, all) in [
    ("skip(gett)", &[long][..]),
    ("skip = gett", &[long]),
    (
      "skip(len, get, get)",
      &["`len` stands in `list(..)`", "`get` is given twice"],
    ),
    ("skip(new, 3)", &["`new` is for a type", "expected a word"]),
    (
      "skip(list(nth), list())",
      &["`nth` is now `at`", "`list()` names nothing"],
    ),
    (
      "skip(get(len)), skip(get = 1)",
      &["write `get`", "expected `,`"],
    ),
    ("skip()", &["`skip()` names nothing"]),
    ("hide", &["write `hide(..)`"]),
  ] {
    let faults = read_in::<Words>("on_field", text).expect_err(text);
    assert_eq!(faults, all, "{text}");
  }
  let mut words = skipped("");
  let name = |name: &str| syn::parse_str::<syn::Ident>(name).expect("a name");
  words.skip = WordsOf::new(vec![vec![name("other")]]);
  let fault = "the value of `skip` cannot be written";
  assert_eq!(write_in("on_type", &words), Err(vec![fault.to_owned()]));
}

#[test]
fn places_of_the_words() {
  let mut cx = Cx::new("on_type");
  let tokens = "skip(get, list(len)), hide(at), skip = mut"
    .parse()
    .expect("tokens");
  let words = read_group::<Words>("x", p::Span::call_site(), tokens, &mut cx).expect("right");
  let places = |around: &Place, words: &[&str]| {
    let places = cx.places(around, words).into_iter();
    places.map(ToString::to_string).collect::<Vec<_>>()
  };
  let item = Place::new(0, vec![]);
  assert_eq!(places(&item, &["skip", "list", "len"]), ["0/0.1.0"]);
  assert_eq!(places(&item, &["skip", "mut"]), ["0/2.0"]);
  let hide = words.hide.place.expect("written");
  assert_eq!(places(&hide, &["at"]), ["0/1.0"]);
  assert_eq!(places(&hide, &[]), ["0/1"]);
}
