//! Cases of names, fields that no word fills, values that a function makes, and defaults of a whole
//! struct.
#![allow(dead_code)]

mod common;

use std::ops::Range;

use attrix::{Arg, Attrix, Each, Flag, List, Switch, syn};
use common::*;
use quote::quote;
use syn::parse::ParseStream;

#[derive(Attrix, Clone, Debug)]
#[attrix(rename_all = "camelCase")]
struct Camel {
  max_len: Option<u8>,
  #[attrix(name = min_len)]
  least: Option<u8>,
  r#type: Flag,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(rename_all = SCREAMING_SNAKE_CASE)]
struct Screaming {
  max_len: Option<u8>,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(rename_all = lowercase)]
enum Lower {
  NoLimit,
  AtMost { max_len: u8 },
}

#[test]
fn cases() {
  let text = "maxLen = 1 , min_len = 2 , type";
  assert_eq!(
    write(&read::<Camel>(text).expect("right")).as_deref(),
    Ok(text)
  );
  assert_eq!(
    faults::<Camel>("max_len = 1"),
    ["unknown word `max_len` in `#[x(..)]`, did you mean `maxLen`?"]
  );
  assert!(read::<Screaming>("MAX_LEN = 1").is_ok());
  assert!(matches!(read::<Lower>("nolimit"), Ok(Lower::NoLimit)));
  assert!(read::<Lower>("atmost(max_len = 3)").is_ok());
}

// Nothing of attrix reads or writes it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Foreign(u8);

#[derive(Attrix, Clone, Debug)]
struct Skips {
  a: Flag,
  #[attrix(skip)]
  seen: Foreign,
  #[attrix(skip, default = Foreign(7))]
  given: Foreign,
}

#[derive(Attrix, Clone, Debug, PartialEq)]
enum SkipVariant {
  On,
  #[attrix(skip, default)]
  Nothing,
  #[attrix(skip)]
  Made(Foreign, Foreign),
}

#[test]
fn what_no_word_fills() {
  let skips = read::<Skips>("a").expect("right");
  assert_eq!((&skips.seen, &skips.given), (&Foreign(0), &Foreign(7)));
  assert_eq!(write(&skips).as_deref(), Ok("a"));
  let fault = "unknown word `sen` in `#[x(..)]`; it takes `a`";
  assert_eq!(faults::<Skips>("sen"), [fault]);
  assert_eq!(read::<SkipVariant>(""), Ok(SkipVariant::Nothing));
  assert_eq!(write(&SkipVariant::Nothing).as_deref(), Ok(""));
  assert_eq!(write(&SkipVariant::On).as_deref(), Ok("on"));
  let fault = "unknown word `made` in `#[x(..)]`; it takes `on`";
  assert_eq!(faults::<SkipVariant>("made"), [fault]);
  assert_eq!(
    write(&SkipVariant::Made(Foreign(0), Foreign(0))),
    Err(vec!["the value of `SkipVariant` cannot be written".into()])
  );
}

#[derive(Clone, Debug, PartialEq)]
struct Even(u8);

impl Even {
  fn new(value: u8) -> Result<Self, String> {
    match value % 2 {
      0 => Ok(Self(value)),
      _ => Err(format!("{value} is odd")),
    }
  }
}

fn range(input: ParseStream<'_>) -> syn::Result<Range<u8>> {
  let from: syn::LitInt = input.parse()?;
  input.parse::<syn::Token![..]>()?;
  let to: syn::LitInt = input.parse()?;
  Ok(from.base10_parse()?..to.base10_parse()?)
}

#[derive(Attrix, Clone, Debug)]
struct Maps {
  #[attrix(map(type = List<u8>, fn = |list: List<u8>| list.0.len(), write = |len| List(vec![0; *len])), allow_same)]
  count: usize,
  #[attrix(try_map(type = u8, fn = "Even::new", write = |even| even.0), default = Even(4))]
  even: Even,
  #[attrix(with(fn = range, write = |range| {
    let (start, end) = (range.start, range.end);
    quote!(#start .. #end)
  }), default = 0..1)]
  range: Range<u8>,
  #[attrix(with = |input| input.parse().map(|_: syn::Ident| Foreign(1)), default)]
  foreign: Foreign,
}

#[test]
fn what_a_function_makes() {
  let maps = read::<Maps>("count(4, 4), even = 2, range = 3..5, foreign = x").expect("right");
  assert_eq!((maps.count, &maps.even), (2, &Even(2)));
  assert_eq!((&maps.range, &maps.foreign), (&(3..5), &Foreign(1)));
  let maps = read::<Maps>("").expect("right");
  assert_eq!((maps.count, &maps.even), (0, &Even(4)));
  assert_eq!((&maps.range, &maps.foreign), (&(0..1), &Foreign(0)));
  assert_eq!(
    write(&maps),
    Err(vec!["the value of `foreign` cannot be written".into()])
  );
  assert_eq!(
    marked::<Maps>("#[x(count = 1, even = 3, range = 1..x)]"),
    [
      ("expected integer literal".into(), "x".into(), "0/2".into()),
      ("3 is odd".into(), "3".into(), "0/1".into()),
    ]
  );
}

#[derive(Attrix, Clone, Debug)]
struct Written {
  #[attrix(try_map(type = u8, fn = Even::new, write = |even| even.0), default = Even(4))]
  even: Even,
  #[attrix(with(fn = range, write = |range| { let end = range.end; quote!(0 .. #end) }), default = 0..1)]
  range: Range<u8>,
}

#[derive(Attrix, Clone, Debug)]
enum MapVariant {
  #[attrix(try_map(type = u8, fn = Even::new, write = |even| even.0))]
  Even(Even),
  #[attrix(with = range)]
  Range(Range<u8>),
}

#[test]
fn what_a_function_writes() {
  assert_eq!(
    write(&read::<Written>("").expect("right")).as_deref(),
    Ok("")
  );
  let written = read::<Written>("even = 4, range = 0..9").expect("right");
  assert_eq!(write(&written).as_deref(), Ok("range = 0 .. 9u8"));
  let even = read::<MapVariant>("even = 2").expect("right");
  assert_eq!(write(&even).as_deref(), Ok("even = 2"));
  let range = read::<MapVariant>("range = 1..2").expect("right");
  assert!(matches!(&range, MapVariant::Range(range) if *range == (1..2)));
  assert!(write(&range).is_err());
}

#[derive(Attrix, Clone, Debug)]
struct Inner {
  deep: Option<u8>,
  deeper: Flag,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(default = Self::usual(3))]
struct Whole {
  size: u8,
  on: Switch,
  text: Option<u8>,
  #[attrix(default = 9)]
  own: u8,
  #[attrix(skip)]
  foreign: Foreign,
  #[attrix(flatten)]
  inner: Inner,
}

impl Whole {
  fn usual(size: u8) -> Self {
    Self {
      size,
      on: Switch(Some(true)),
      text: None,
      own: 1,
      foreign: Foreign(5),
      inner: Inner {
        deep: Some(1),
        deeper: Flag(false),
      },
    }
  }
}

#[test]
fn one_default_for_all() {
  let whole = read::<Whole>("").expect("right");
  assert_eq!((whole.size, whole.own, whole.inner.deep), (3, 9, Some(1)));
  assert_eq!(whole.foreign, Foreign(5));
  assert_eq!(write(&whole).as_deref(), Ok(""));
  let whole = read::<Whole>("size = 4, on = false, deeper").expect("right");
  assert_eq!((whole.size, whole.inner.deep), (4, None));
  let text = "size = 4 , on = false , deeper";
  assert_eq!(write(&whole).as_deref(), Ok(text));
  // It is not the default, and no word says so.
  let mut whole = read::<Whole>("").expect("right");
  whole.on = Switch(None);
  assert_eq!(
    write(&whole),
    Err(vec!["the value of `on` cannot be written".into()])
  );
}

#[derive(Attrix, Clone, Debug, PartialEq)]
#[attrix(alone = Self { max: 10, strict: Flag(true) }, eq = Self::from_range)]
struct Limit {
  max: u8,
  strict: Flag,
}

impl Limit {
  fn from_range(input: ParseStream<'_>) -> syn::Result<Self> {
    input.parse::<syn::Token![..]>()?;
    let max: syn::LitInt = input.parse()?;
    Ok(Self {
      max: max.base10_parse()?,
      strict: Flag(false),
    })
  }
}

#[derive(Attrix, Clone, Debug)]
struct Limits {
  limit: Option<Limit>,
  #[attrix(join)]
  one: Option<Limit>,
  many: List<Limit>,
}

#[test]
fn short_forms_of_the_author() {
  for (text, short) in [
    ("limit", "limit"),
    ("limit = ..4", "limit (max = 4)"),
    ("limit(max = 10, strict)", "limit"),
    ("one(max = 1), one(strict)", "one (max = 1 , strict)"),
  ] {
    let limits = read::<Limits>(text).expect("right");
    assert_eq!(write(&limits).as_deref(), Ok(short));
  }
  let limits = read::<Limits>("many(..1, ..2), many = ..1").expect("right");
  assert_eq!(limits.many.0.len(), 3);
  assert_eq!(
    faults::<Limits>("one, one(max = 1)"),
    ["`one` is given twice"]
  );
  assert_eq!(
    faults::<Limits>("limit()"),
    ["`max` is missing in `#[x(limit(..))]`"]
  );
  assert_eq!(faults::<Limits>("limit = 3"), ["expected `..`"]);
}

#[derive(Attrix, Clone, Debug)]
struct Args {
  #[attrix(map(type = Option<Arg>, fn = |arg: Option<Arg>| arg.is_some()))]
  is_given: bool,
}

#[test]
fn a_function_gets_what_may_be_left_out() {
  assert!(!read::<Args>("").expect("right").is_given);
  assert!(read::<Args>("is_given = 3").expect("right").is_given);
}

#[derive(Attrix, Clone, Debug)]
#[attrix(key = id)]
struct Keyed {
  #[attrix(main, map(type = u32, fn = u64::from))]
  id: u64,
  loud: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct AllKeyed {
  item: Each<Keyed>,
}

#[test]
fn a_key_without_a_written_form() {
  assert!(read::<AllKeyed>("item(id = 1), item = 2, item(loud, id = 3)").is_ok());
  for text in ["item(id = 1), item(loud, id = 1)", "item(id = 1), item = 1"] {
    assert_eq!(
      faults::<AllKeyed>(text),
      ["`id = 1` is given twice"],
      "{text}"
    );
  }
}
