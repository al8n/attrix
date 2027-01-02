//! The lookup of a word, and what is said of a name that is none.
#![allow(dead_code, unexpected_cfgs)]

mod common;

use attrix::{Attrix, Flag, Words};
use common::*;

#[derive(Attrix, Clone, Debug)]
#[attrix(of = "the library")]
struct Seq {
  #[attrix(was(vec, members))]
  seq: Flag,
  len: Option<Number>,
  #[attrix(feature = "rand")]
  rand: Flag,
  #[attrix(only(on_field))]
  name: Option<Any>,
  skip: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct OnType {
  ctor: Flag,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(
  contexts(on_type = "a type", on_field = "a field"),
  elsewhere(OnType = "a type, and not for a field")
)]
struct Top {
  tag: Option<Number>,
  #[attrix(flatten, hide(skip), rename(seq = list))]
  seq: Seq,
}

fn on_type(text: &str) -> Vec<String> {
  read_in::<Top>("on_type", text).err().unwrap_or_default()
}

#[test]
fn a_word_of_a_group_by_its_new_name() {
  let top = read_in::<Top>("on_type", "list, len = 3").expect("right");
  assert!(top.seq.seq.0);
  assert_eq!(top.seq.len.map(|len| len.0), Some(3));
  assert_eq!(
    on_type("seq"),
    ["unknown word `seq` in `#[x(..)]`; it takes `tag`, `list`, `len`"]
  );
}

#[test]
fn a_name_near_to_a_word() {
  assert_eq!(
    on_type("lenn = 3"),
    ["unknown word `lenn` in `#[x(..)]`, did you mean `len`?"]
  );
}

#[test]
fn a_hidden_word_is_unknown_and_not_proposed() {
  for word in ["skip", "skp"] {
    let text = format!("unknown word `{word}` in `#[x(..)]`; it takes `tag`, `list`, `len`");
    assert_eq!(on_type(word), [text]);
  }
}

#[test]
fn an_earlier_name_answers_with_the_users_name() {
  assert_eq!(on_type("vec"), ["`vec` is now `list`"]);
  assert_eq!(on_type("members(push)"), ["`members` is now `list`"]);
}

#[test]
fn a_word_of_another_place() {
  assert_eq!(
    on_type("ctor"),
    ["`ctor` is for a type, and not for a field"]
  );
}

#[test]
fn a_word_of_another_context() {
  assert_eq!(on_type("name = a"), ["`name` is for a field"]);
  assert!(
    read_in::<Top>("on_field", "name = a")
      .expect("right")
      .seq
      .name
      .is_some()
  );
}

#[test]
fn a_word_whose_feature_is_off() {
  assert_eq!(
    on_type("rand"),
    ["`rand` needs the feature `rand` of the library"]
  );
  assert_eq!(
    on_type("rand(with = f)"),
    ["`rand` needs the feature `rand` of the library"]
  );
}

#[derive(Attrix, Clone, Debug)]
#[attrix(of = "the library")]
struct Short {
  #[attrix(name = type, main, feature = "types")]
  ty: Option<Ty>,
}
#[derive(Attrix, Clone, Debug)]
struct From {
  from: Option<Short>,
}

#[test]
fn a_short_form_whose_feature_is_off() {
  let text = "`type` needs the feature `types` of the library";
  assert_eq!(faults::<From>("from(type = U)"), [text]);
  assert_eq!(faults::<From>("from = U"), [text]);
}

#[test]
fn a_context_that_the_group_does_not_name() {
  assert_eq!(
    faults::<Top>("tag = 3"),
    ["a mistake of this macro, and not yours: `Top` is not read in the context ``"]
  );
}

// At every depth: the word is hidden inside the parentheses of another one as well.
#[derive(Attrix, Clone, Debug)]
struct Inner {
  #[attrix(only(rust))]
  string: Flag,
  bytes: Flag,
}
#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(rust = "Rust", schema = "a schema"))]
struct Outer {
  list: Option<Inner>,
}

#[test]
fn a_context_goes_into_the_parentheses() {
  assert!(read_in::<Outer>("rust", "list(string)").is_ok());
  assert!(read_in::<Outer>("schema", "list(bytes)").is_ok());
  let refused = read_in::<Outer>("schema", "list(string)").expect_err("wrong");
  assert_eq!(refused, ["`string` is for Rust"]);
}

// Two words of one name, of two contexts.
#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(left = "the left", right = "the right"))]
struct Split {
  #[attrix(name = w, only(left))]
  a: Option<Number>,
  #[attrix(name = w, only(right))]
  b: Flag,
}

#[test]
fn each_context_has_its_own_word() {
  assert_eq!(
    read_in::<Split>("left", "w = 3")
      .expect("right")
      .a
      .map(|a| a.0),
    Some(3)
  );
  assert!(read_in::<Split>("right", "w").expect("right").b.0);
  assert_eq!(
    read_in::<Split>("right", "w = 3").expect_err("wrong"),
    ["write `w`"]
  );
}

#[derive(Attrix, Clone, Debug)]
struct Many {
  #[attrix(name = first)]
  a: Flag,
}

#[test]
fn a_long_list_is_not_printed() {
  const WORD: Entry = Entry::of::<Flag>("");
  macro_rules! words {
    ($($name:literal)*) => { &[$(Entry { name: $name, ..WORD }),*] };
  }
  const TWELVE: &[Entry] =
    words!("aaaa" "bbbb" "cccc" "dddd" "eeee" "ffff" "gggg" "hhhh" "iiii" "jjjj" "kkkk" "llll");
  #[derive(Clone, Debug)]
  struct List<const LONG: bool>;
  impl<const LONG: bool> Words for List<LONG> {
    const RAW: Table = Table {
      own: TWELVE,
      groups: if LONG {
        &[Group {
          ..Group::of::<Many>("many")
        }]
      } else {
        &[]
      },
      ..Table::EMPTY
    };
    const TABLE: Table = Self::RAW.checked();
    const REQUIRED: bool = false;
    type Draft = ();
    fn words_read((): &mut (), _: p::Word<'_>, _: &mut attrix::Cx) {}
    fn words_state((): &(), _: Option<&str>) -> p::State {
      p::State::No
    }
    fn words_finish((): (), _: &mut attrix::Cx) -> Option<Self> {
      Some(Self)
    }
    fn words_write(&self, _: &mut p::Writer, _: &mut attrix::Cx) {}
  }
  let twelve = faults::<List<false>>("zzzz");
  assert!(twelve[0].ends_with("`kkkk`, `llll`"), "{twelve:?}");
  assert_eq!(
    faults::<List<true>>("zzzz"),
    ["unknown word `zzzz` in `#[x(..)]`"]
  );
}

#[test]
fn a_word_under_many_groups_is_found_at_once() {
  let mut table: &'static Table = &Short::TABLE;
  for _ in 0..60 {
    let group = Group {
      table,
      ..Group::of::<Short>("below")
    };
    let groups = Box::leak(Box::new([group]));
    table = Box::leak(Box::new(Table {
      groups,
      ..Table::EMPTY
    }));
  }
  assert!(table.step("type", None).is_some());
}

#[derive(Attrix, Clone, Debug)]
struct Init {
  #[attrix(main, was(path))]
  value: attrix::Arg,
}

#[derive(Attrix, Clone, Debug)]
struct FieldInit {
  init: Option<Init>,
}

#[derive(Attrix, Clone, Debug)]
struct TwoRequired {
  #[attrix(was(path))]
  value: attrix::Arg,
  other: u8,
}

#[derive(Attrix, Clone, Debug)]
struct RenamedRequired {
  #[attrix(flatten, rename(value = expr))]
  init: Init,
}

#[derive(Attrix, Clone, Debug)]
enum RenamedChoice {
  #[attrix(was(old))]
  New,
}

#[test]
fn renamed_word_is_not_also_reported_as_missing() {
  assert_eq!(
    faults::<FieldInit>("init(path = x)"),
    ["`path` is now `value`"]
  );
  assert_eq!(faults::<Init>("path = x"), ["`path` is now `value`"]);
  assert_eq!(
    faults::<RenamedRequired>("path = x"),
    ["`path` is now `expr`"]
  );
  assert_eq!(faults::<RenamedChoice>("old"), ["`old` is now `new`"]);
  // A different required word that was not tried is still reported as missing.
  assert_eq!(
    faults::<TwoRequired>("path = x"),
    ["`path` is now `value`", "`other` is missing in `#[x(..)]`"]
  );
}
