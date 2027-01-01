//! Enums: words of which one may be there.

#![allow(dead_code, unexpected_cfgs, clippy::large_enum_variant)]

mod common;

use attrix::{Attrix, Flag, Func, List, Switch, Value, Words, syn};
use common::*;
use syn::{Ident, parse_quote};

/// How a value is written.
#[derive(Attrix, Clone, Debug)]
enum Label {
  /// Text.
  String,
  Bytes,
  #[attrix(name = int, was(num))]
  Integer,
  List(Box<Label>),
  Map {
    key: Box<Label>,
    value: Box<Label>,
    #[attrix(default)]
    repeated: Flag,
  },
}

fn value<V: Value>(text: &str) -> Result<V, Vec<String>> {
  read::<One<V>>(text).map(|one| one.0)
}

fn wrong<V: Value>(text: &str) -> Vec<String> {
  value::<V>(text).err().expect("it is refused")
}

/// Reads and writes, and then again; `short` is what is written.
#[track_caller]
fn same<G: Words>(text: &str, short: &str) {
  let dense = |text: &str| text.split_whitespace().collect::<String>();
  for text in [text, short] {
    let value = read::<G>(text).unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
    let written = write(&value).unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
    assert_eq!(dense(&written), dense(short));
  }
}

#[test]
fn as_the_value_of_a_word() {
  for (text, short) in [
    ("v = string", "v = string"),
    ("v = \"string\"", "v = string"),
    ("v(string)", "v = string"),
    ("v = int", "v = int"),
    ("v(list(string))", "v(list = string)"),
    ("v(list = bytes)", "v(list = bytes)"),
    ("v(list(list(int)))", "v(list(list = int))"),
    (
      "v(map(value(list(int)), key = string))",
      "v(map(key = string, value(list = int)))",
    ),
    (
      "v(map(key = int, value = int, repeated))",
      "v(map(key = int, value = int, repeated))",
    ),
  ] {
    same::<One<Label>>(text, short);
  }
  let Label::Map { key, repeated, .. } =
    value::<Label>("v(map(key = bytes, value = int, repeated))").expect("right")
  else {
    panic!("a map");
  };
  assert!(matches!(*key, Label::Bytes) && repeated.0);
}

#[test]
fn what_is_refused() {
  assert_eq!(
    wrong::<Label>("v = strng"),
    ["unknown word `strng` in `#[x(v(..))]`, did you mean `string`?"]
  );
  assert_eq!(
    wrong::<Label>("v(strng)"),
    [
      "unknown word `strng` in `#[x(v(..))]`, did you mean `string`?",
      "one of `string`, `bytes`, `int`, `list`, `map` is missing in `#[x(v(..))]`",
    ]
  );
  assert_eq!(wrong::<Label>("v = num"), ["`num` is now `int`"]);
  assert_eq!(
    wrong::<Label>("v = list"),
    ["write `v(list = ..)` or `v(list(..))`"]
  );
  assert_eq!(
    wrong::<Label>("v = list(string)"),
    ["write `v(list = ..)` or `v(list(..))`"]
  );
  assert_eq!(wrong::<Label>("v = 3").len(), 1);
  assert_eq!(wrong::<Label>("v"), ["write `v = ..` or `v(..)`"]);
  assert_eq!(
    wrong::<Label>("v()"),
    ["one of `string`, `bytes`, `int`, `list`, `map` is missing in `#[x(v(..))]`"]
  );
  assert_eq!(wrong::<Label>(""), ["`v` is missing in `#[x(..)]`"]);
  assert_eq!(
    wrong::<Label>("v(map(key = int))"),
    ["`value` is missing in `#[x(v(map(..)))]`"]
  );
  assert_eq!(
    wrong::<Label>("v(string, string)"),
    ["`string` is given twice"]
  );
}

#[test]
fn two_words_of_one_enum() {
  assert_eq!(
    marked::<One<Label>>("#[x(v(string, list(int)))]"),
    [(
      "`list` cannot stand beside `string`".into(),
      "list".into(),
      "0/0.1".into()
    )]
  );
}

#[derive(Attrix, Clone, Debug)]
enum Missing {
  OrDefault,
  OrElse(Func),
  OkOrElse(Func),
}

// Its words stand beside the others, and one of them has to be there.
#[derive(Attrix, Clone, Debug)]
struct Needed {
  skip: Flag,
  #[attrix(flatten)]
  missing: Missing,
}

#[derive(Attrix, Clone, Debug)]
struct Maybe {
  skip: Flag,
  #[attrix(flatten, rename(or_else = otherwise))]
  missing: Option<Missing>,
}

#[test]
fn flattened() {
  same::<Needed>("or_default, skip", "skip, or_default");
  same::<Needed>("ok_or_else = a::b", "ok_or_else = a::b");
  assert_eq!(
    faults::<Needed>("skip"),
    ["one of `or_default`, `or_else`, `ok_or_else` is missing in `#[x(..)]`"]
  );
  assert_eq!(faults::<Needed>("or_else"), ["write `or_else = ..`"]);
  assert_eq!(
    faults::<Needed>("or_else = f, or_default"),
    ["`or_default` cannot stand beside `or_else`"]
  );
  same::<Maybe>("skip", "skip");
  same::<Maybe>("otherwise = |x| x", "otherwise = |x| x");
  let refused = faults::<Maybe>("otherwise = f, or_default");
  assert_eq!(refused, ["`or_default` cannot stand beside `otherwise`"]);
}

#[derive(Attrix, Clone, Debug)]
struct Fixed {
  skip: Flag,
  #[attrix(flatten, fix(or_else = f))]
  missing: Missing,
}

#[test]
fn a_variant_that_a_layer_gives() {
  let fixed = read::<Fixed>("skip").expect("right");
  assert!(matches!(fixed.missing, Missing::OrElse(_)));
  assert_eq!(write(&fixed).as_deref(), Ok("skip"));
  assert_eq!(
    faults::<Fixed>("or_default"),
    ["`or_default` cannot be written here"]
  );
  assert!(value::<Fixed>("v").is_ok());
  let other = Fixed {
    missing: Missing::OrDefault,
    ..fixed
  };
  assert!(write(&other).is_err());
}

#[derive(Attrix, Clone, Copy, Debug, PartialEq)]
enum Case {
  #[attrix(default)]
  Snake,
  Camel,
  #[attrix(feature = "kebab")]
  Kebab,
}

#[derive(Attrix, Clone, Debug)]
struct Cases {
  #[attrix(flatten)]
  case: Case,
  other: Option<Case>,
  all: List<Case>,
}

#[test]
fn a_variant_that_is_the_default() {
  let cases = read::<Cases>("").expect("right");
  assert_eq!((cases.case, cases.other), (Case::Snake, None));
  same::<Cases>("snake", "");
  same::<Cases>("camel, other(snake)", "other, camel");
  same::<Cases>("other = camel", "other = camel");
  same::<Cases>("all(camel), other", "other, all = camel");
  assert!(faults::<Cases>("other = kebab")[0].starts_with("`kebab` needs the feature `kebab` of "));
}

// A variant whose words stand there without one of its own.
#[derive(Attrix, Clone, Debug)]
struct Of {
  string: Flag,
  #[attrix(needs(string))]
  repeated: Flag,
}
#[derive(Attrix, Clone, Debug)]
enum Listed<X: Words = Of> {
  Any,
  #[attrix(flatten)]
  Of(X),
  Pair {
    first: Ident,
    second: Option<Ident>,
  },
}

#[test]
fn a_variant_that_is_a_group() {
  same::<One<Listed>>("v(repeated, string)", "v(string, repeated)");
  same::<One<Listed>>("v = any", "v = any");
  same::<One<Listed>>("v(pair(first = a))", "v(pair(first = a))");
  assert_eq!(
    wrong::<Listed>("v(repeated)"),
    ["`repeated` needs `string`"]
  );
  assert_eq!(
    wrong::<Listed>("v(string, any)"),
    ["`any` cannot stand beside `string`"]
  );
  let silent: Listed = Listed::Of(Of {
    string: Flag(false),
    repeated: Flag(false),
  });
  assert_eq!(
    write(&One(silent)).expect_err("wrong"),
    ["the value of `Of` cannot be written"]
  );
  let pair: Listed = Listed::Pair {
    first: parse_quote!(a),
    second: None,
  };
  assert_eq!(write(&One(pair)).as_deref(), Ok("v (pair (first = a))"));
}

// By the name of an attribute, as a struct.
#[derive(Attrix, Clone, Debug)]
#[attrix(name = show)]
enum Show {
  Plain,
  With(Func),
}

#[test]
fn from_an_attribute() {
  let item: syn::ItemStruct = parse_quote!(
    #[show(with = f)]
    struct S;
  );
  let show = Show::from_attributes(p::Span::call_site(), &item.attrs).expect("right");
  assert!(matches!(show, Show::With(_)));
}

// Names that the written code has for itself.
#[derive(Attrix, Clone, Debug)]
enum Names {
  Draft { revision: u32 },
  Entry { __of: u32 },
}

#[test]
fn names_that_the_written_code_uses() {
  same::<One<Names>>("v(draft(revision = 1))", "v(draft(revision = 1))");
  same::<One<Names>>("v(entry(__of = 2))", "v(entry(__of = 2))");
}

// The names that the written code has constants for.
#[allow(clippy::upper_case_acronyms)]
#[derive(Attrix, Clone, Copy, Debug, PartialEq, Eq)]
enum Encoding {
  RAW,
  TABLE,
  Json,
}

#[test]
fn variants_with_the_names_of_constants() {
  assert_eq!(read::<Encoding>("raw"), Ok(Encoding::RAW));
  assert_eq!(read::<Encoding>("table"), Ok(Encoding::TABLE));
  assert_eq!(write(&Encoding::RAW).as_deref(), Ok("raw"));
}

/// No variant is its word alone.
#[derive(Attrix, Clone, Debug)]
enum Tracing {
  Custom { trace: Flag },
  Level(Option<u8>),
}

#[derive(Attrix, Clone, Debug)]
struct WithTracing {
  mode: Option<Tracing>,
}

#[test]
fn an_enum_without_a_short_form_is_written_in_parentheses() {
  let value = read::<WithTracing>("mode(custom())").expect("right");
  let text = write(&value).expect("it can be written");
  assert_eq!(text, "mode (custom)");
  assert!(read::<WithTracing>(&text).is_ok());
}

#[derive(Attrix, Clone, Debug)]
enum Custom {
  Off,
  #[attrix(no_alone)]
  Custom(Switch),
}

#[derive(Attrix, Clone, Debug)]
struct Ids {
  #[attrix(main, no_eq)]
  ids: List<u8>,
}

#[derive(Attrix, Clone, Debug)]
struct Short {
  mode: Option<Custom>,
  group: Option<Ids>,
}

#[test]
fn the_short_form_has_the_restrictions_of_the_long_one() {
  let text = |text| read::<Short>(text).map(|value| write(&value).expect("it can be written"));
  assert_eq!(text("mode(off)").as_deref(), Ok("mode = off"));
  assert_eq!(
    text("mode(custom = true)").as_deref(),
    Ok("mode (custom = true)")
  );
  assert_eq!(text("group(ids(1))").as_deref(), Ok("group (ids (1))"));
  assert_eq!(faults::<Short>("mode(custom)"), ["write `custom = ..`"]);
  assert_eq!(
    faults::<Short>("mode = custom"),
    ["write `mode(custom = ..)`"]
  );
  assert_eq!(
    faults::<Short>("group = 1"),
    ["write `group` or `group(..)`"]
  );
}

#[derive(Attrix, Clone, Debug)]
struct Detail {
  enabled: Flag,
  #[attrix(default)]
  count: u8,
  #[attrix(default)]
  size: u8,
}

#[derive(Attrix, Clone, Debug)]
enum Work {
  #[attrix(default)]
  Off,
  #[attrix(flatten, fix(enabled))]
  Manual(Detail),
}

#[test]
fn a_flattened_variant_keeps_a_word_that_tells_it() {
  for (text, short) in [
    ("count = 0", "count = 0"),
    ("size = 0", "count = 0"),
    ("size = 3", "size = 3"),
    ("off", ""),
  ] {
    let value = read::<Work>(text).expect("right");
    assert_eq!(write(&value).as_deref(), Ok(short));
  }
}
