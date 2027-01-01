//! Names that the user chooses, in a word of their own and beside the words of a group.
#![allow(dead_code, unexpected_cfgs)]

mod common;

use std::collections::{BTreeMap, HashMap};

use attrix::{Any, Attrix, Flag, List, Named};
use common::{marked, read_in, *};

#[derive(Attrix, Clone, Debug)]
struct Flags {
  flags: Named<u32>,
  #[attrix(allow_same)]
  twice: Named<Option<u8>>,
  map: BTreeMap<String, u8>,
  hash: HashMap<syn::Ident, List<u8>>,
}

#[test]
fn names_keep_their_order() {
  let text = "flags(WRITE = 2, READ = 1), flags(type = 3)";
  let flags = read::<Flags>(text).expect("right");
  let names: Vec<_> = flags
    .flags
    .0
    .iter()
    .map(|(name, _)| name.to_string())
    .collect();
  assert_eq!(names, ["WRITE", "READ", "type"]);
  let text = "flags (WRITE = 2 , READ = 1 , type = 3)";
  assert_eq!(write(&flags).as_deref(), Ok(text));
  assert_eq!(
    marked::<Flags>("#[x(flags(a = 1, a = 2, b = c), flags(\"b\" = 3, d))]"),
    [
      ("`a` is given twice".into(), "a".into(), "0/0.1".into()),
      (
        "expected integer literal".into(),
        "c".into(),
        "0/0.2".into()
      ),
      ("`b` is given twice".into(), "\"b\"".into(), "0/1.0".into()),
      ("write `d = ..`".into(), "d".into(), "0/1.1".into()),
    ]
  );
  assert_eq!(faults::<Flags>("flags()"), ["`flags()` names nothing"]);
  let flags = read::<Flags>("twice(a = 1, a = 2)").expect("right");
  assert_eq!(write(&flags).as_deref(), Ok("twice (a = 1 , a = 2)"));
}

#[test]
fn maps() {
  let flags = read::<Flags>("map(b = 2, a = 1), hash(z(1, 2), y = 3)").expect("right");
  assert_eq!(flags.map["a"], 1);
  let text = "map (a = 1 , b = 2) , hash (y = 3 , z (1 , 2))";
  assert_eq!(write(&flags).as_deref(), Ok(text));
  assert_eq!(faults::<Flags>("map(b = 2, b = 1)"), ["`b` is given twice"]);
  let mut flags = read::<Flags>("").expect("right");
  flags.map.insert("no name".into(), 1);
  let fault = "the value of `map` cannot be written";
  assert_eq!(write(&flags), Err(vec![fault.into()]));
}

#[derive(Attrix, Clone, Debug)]
struct Layout {
  size: Option<u8>,
  #[attrix(was(pack))]
  packed: Flag,
  #[attrix(feature = "kebab")]
  simd: Flag,
  hidden: Flag,
  #[attrix(only(on_type))]
  repr: Option<u8>,
  #[attrix(rest)]
  others: Named<Any>,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(
  contexts(on_type = "a type", on_field = "a field"),
  elsewhere(Elsewhere = "a variant")
)]
struct Outer {
  own: Flag,
  #[attrix(flatten, hide(hidden), rename(size = width))]
  layout: Option<Layout>,
}

#[derive(Attrix, Clone, Debug)]
struct Elsewhere {
  discriminant: Flag,
}

fn fault_in(context: &'static str, text: &str) -> String {
  read_in::<Outer>(context, text)
    .expect_err("wrong")
    .join(", ")
}

#[test]
fn words_that_no_table_knows() {
  let text = "own , width = 1 , serde = \"a b\" , other (x , = y) , alone";
  let outer = read_in::<Outer>("on_field", text).expect("right");
  let others = &outer.layout.as_ref().expect("there").others.0;
  assert!(
    matches!(&others[..], [(_, Any::Eq(_)), (_, Any::Paren(_)), (name, Any::Alone)] if name == "alone")
  );
  assert_eq!(write_in("on_field", &outer).as_deref(), Ok(text));
  // The words of the map end at their comma.
  let outer = read_in::<Outer>("on_field", "ty = Map<A, B>, f = |a, b| a").expect("right");
  assert_eq!(outer.layout.expect("there").others.0.len(), 2);
}

#[test]
fn what_a_table_knows_is_no_name_of_the_users() {
  for (text, fault) in [
    ("pack", "`pack` is now `packed`"),
    ("discriminant", "`discriminant` is for a variant"),
    ("repr = 1", "`repr` is for a type"),
    ("hidden", "`hidden` cannot be written here"),
    ("size = 1", "`size` cannot be written here"),
    ("simd", "`simd` needs the feature `kebab` of attrix"),
    (
      "widht = 1",
      "did you mean `width`? If `widht` is a name of your own, write `\"widht\"`",
    ),
    ("serde, serde = 1", "`serde` is given twice"),
  ] {
    assert_eq!(fault_in("on_field", text), fault, "{text}");
  }
}

#[test]
fn a_name_in_quotes_is_always_the_users() {
  let text = "\"widht\" = 1 , \"hidden\" , plain";
  let outer = read_in::<Outer>("on_field", text).expect("right");
  assert_eq!(write_in("on_field", &outer).as_deref(), Ok(text));
  assert_eq!(fault_in("on_field", "\"a b\" = 1"), "expected a word");
  assert_eq!(faults::<Elsewhere>("\"discriminant\""), ["expected a word"]);
}

#[derive(Attrix, Clone, Debug)]
struct Row {
  len: Option<u8>,
  #[attrix(rest, allow_same)]
  cells: Named<Elsewhere>,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(default)]
struct WithDefault {
  row: Option<Row>,
  #[attrix(rest)]
  map: BTreeMap<String, u8>,
}

impl Default for WithDefault {
  fn default() -> Self {
    Self {
      row: None,
      map: [("a".to_owned(), 1)].into(),
    }
  }
}

#[test]
fn a_rest_of_groups_and_one_with_a_default() {
  let text = "row (len = 1 , a (discriminant) , a)";
  let value = read::<WithDefault>(text).expect("right");
  assert_eq!(value.map["a"], 1);
  assert_eq!(write(&value).as_deref(), Ok(text));
  let value = read::<WithDefault>("b = 2").expect("right");
  assert_eq!(value.map.len(), 1);
  assert_eq!(write(&value).as_deref(), Ok("b = 2"));
  let value = WithDefault {
    row: None,
    map: BTreeMap::new(),
  };
  let fault = "the value of `map` cannot be written";
  assert_eq!(write(&value), Err(vec![fault.into()]));
}

#[derive(Attrix, Clone, Debug)]
struct Node {
  #[attrix(main)]
  value: Option<u32>,
  need: Option<Need>,
  #[attrix(rest)]
  children: Named<Node>,
}

#[derive(Attrix, Clone, Debug)]
struct Need {
  n: u32,
}

#[derive(Attrix, Clone, Debug)]
struct Needs {
  flags: Named<Need>,
}

#[test]
fn a_name_of_the_users_sets_the_main_word() {
  let text = "a = 1 , b (value = 2 , c = 3)";
  let node = read::<Node>(text).expect("right");
  assert_eq!(node.children.0[0].1.value, Some(1));
  assert_eq!(write(&node).as_deref(), Ok(text));
}

#[test]
fn a_group_under_a_name_is_named_once() {
  let missing = "`n` is missing in `#[x(flags(READ(..)))]`";
  assert_eq!(faults::<Needs>("flags(READ())"), [missing]);
  let missing = "`n` is missing in `#[x(a(need(..)))]`";
  assert_eq!(faults::<Node>("a(need())"), [missing]);
}
