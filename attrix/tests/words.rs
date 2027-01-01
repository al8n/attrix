//! The lookup of a word, and what is said of a name that is none.

mod common;

use attrix::{Flag, Words};
use common::*;

group! {
  Seq { seq: Flag, len: Option<Number>, rand: Flag, name: Option<Any>, skip: Flag }
  main: None,
  own: &[
    Entry { was: &["vec", "members"], ..Entry::of::<Flag>("seq") },
    Entry::of::<Option<Number>>("len"),
    Entry {
      feature: Some(Feature { name: "rand", of: "the library", on: false }),
      ..Entry::of::<Flag>("rand")
    },
    Entry { only: &["on_field"], ..Entry::of::<Option<Any>>("name") },
    Entry::of::<Flag>("skip"),
  ],
}

group! {
  OnType { ctor: Flag }
  main: None,
  own: &[Entry::of::<Flag>("ctor")],
}

group! {
  Top { tag: Option<Number> } { seq: Seq }
  main: None,
  own: &[Entry::of::<Option<Number>>("tag")],
  groups: &[Group { hide: &["skip"], rename: &[("seq", "list")], ..Group::of::<Seq>("seq") }],
  contexts: &[("on_type", "a type"), ("on_field", "a field")],
  elsewhere: &[(p::table_of::<OnType>, "a type, and not for a field")],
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

group! {
  Short { ty: Option<Ty> }
  main: Some(("type", <Option<Ty> as attrix::Value>::FORMS)),
  own: &[Entry {
    feature: Some(Feature { name: "types", of: "the library", on: false }),
    ..Entry::of::<Option<Ty>>("type")
  }],
}
group! {
  From { from: Option<Short> }
  main: None,
  own: &[Entry::of::<Option<Short>>("from")],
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
group! {
  Inner { string: Flag, bytes: Flag }
  main: None,
  own: &[
    Entry { only: &["rust"], ..Entry::of::<Flag>("string") },
    Entry::of::<Flag>("bytes"),
  ],
}
group! {
  Outer { list: Option<Inner> }
  main: None,
  own: &[Entry::of::<Option<Inner>>("list")],
  contexts: &[("rust", "Rust"), ("schema", "a schema")],
}

#[test]
fn a_context_goes_into_the_parentheses() {
  assert!(read_in::<Outer>("rust", "list(string)").is_ok());
  assert!(read_in::<Outer>("schema", "list(bytes)").is_ok());
  let refused = read_in::<Outer>("schema", "list(string)").expect_err("wrong");
  assert_eq!(refused, ["`string` is for Rust"]);
}

// Two words of one name, of two contexts.
group! {
  Split { a: Option<Number>, b: Flag }
  main: None,
  own: &[
    Entry { only: &["left"], ..Entry::of::<Option<Number>>("w") },
    Entry { only: &["right"], ..Entry::of::<Flag>("w") },
  ],
  contexts: &[("left", "the left"), ("right", "the right")],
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

group! {
  Many { a: Flag }
  main: None,
  own: &[Entry::of::<Flag>("first")],
  groups: &[],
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
