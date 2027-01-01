//! Groups as they are written, and the values that cannot be.

mod common;

use attrix::{Flag, List, Switch, Value, Words, syn};
use common::*;
use syn::{Ident, Visibility, parse_quote};

group! {
  View { skip: Flag, vis: Option<Visibility>, name: Option<Ident> }
  main: None,
  own: &[
    Entry::of::<Flag>("skip"),
    Entry::of::<Option<Visibility>>("vis"),
    Entry::of::<Option<Ident>>("name"),
  ],
}

macro_rules! up {
  ($name:ident: $group:ty) => {
    group! {
      $name { z: Flag } { view: $group }
      main: None,
      own: &[Entry::of::<Flag>("z")],
      groups: &[Group {
        hide: &["skip"],
        rename: &[("name", "called")],
        fix: &[("vis", "pub(crate)")],
        ..Group::of::<$group>("view")
      }],
    }
  };
}
up!(Up: View);
up!(Maybe: Option<View>);

fn view() -> View {
  View {
    skip: Flag(false),
    vis: Some(parse_quote!(pub(crate))),
    name: None,
  }
}

#[test]
fn what_was_read_is_written_by_the_users_names() {
  for text in ["z , called = a", "called = a", ""] {
    assert_eq!(
      write(&read::<Up>(text).expect("right")).as_deref(),
      Ok(text)
    );
    assert_eq!(
      write(&read::<Maybe>(text).expect("right")).as_deref(),
      Ok(text)
    );
  }
}

#[test]
fn a_hidden_word_that_is_set() {
  let up = Up {
    z: Flag(true),
    view: View {
      skip: Flag(true),
      ..view()
    },
  };
  assert_eq!(
    write(&up).expect_err("wrong"),
    ["the value sets `skip`, which cannot be written here"]
  );
}

#[test]
fn a_fixed_word_with_another_value() {
  let text = "the value has another `vis` than `pub(crate)`, which this macro gives it";
  for vis in [Some(parse_quote!(pub)), None] {
    let up = Up {
      z: Flag(true),
      view: View { vis, ..view() },
    };
    assert_eq!(write(&up).expect_err("wrong"), [text]);
  }
  // By what it means, and not by how the author wrote it.
  group! {
    Quoted {} { view: View }
    main: None,
    own: &[],
    groups: &[Group { fix: &[("vis", "\"pub(crate)\"")], ..Group::of::<View>("view") }],
  }
  assert_eq!(write(&Quoted { view: view() }).as_deref(), Ok(""));
}

#[test]
fn an_optional_group() {
  assert_eq!(
    write(&Maybe {
      z: Flag(true),
      view: None
    })
    .as_deref(),
    Ok("z")
  );
  let named = View {
    name: Some(parse_quote!(a)),
    ..view()
  };
  assert_eq!(
    write(&Maybe {
      z: Flag(false),
      view: Some(named)
    })
    .as_deref(),
    Ok("called = a")
  );
  // It would be read as `None`.
  let bare = Maybe {
    z: Flag(true),
    view: Some(view()),
  };
  assert_eq!(
    write(&bare).expect_err("wrong"),
    ["the value of `View` cannot be written"]
  );
}

// Each layer hides, renames or fixes what the one below has left.
group! {
  Above {} { up: Up }
  main: None,
  own: &[],
  groups: &[Group {
    rename: &[("called", "by")],
    fix: &[("z", "")],
    ..Group::of::<Up>("up")
  }],
}

#[test]
fn two_layers() {
  let above = read::<Above>("by = a").expect("right");
  assert!(above.up.z.0);
  assert_eq!(write(&above).as_deref(), Ok("by = a"));
  let mut off = above.clone();
  off.up.z = Flag(false);
  assert_eq!(
    write(&off).expect_err("wrong"),
    ["the value is without `z`, which this macro gives it"]
  );
  let mut vis = above;
  vis.up.view.vis = None;
  assert_eq!(write(&vis).expect_err("wrong").len(), 1);
}

group! {
  Front { name: Option<Ident>, rand: Flag }
  main: None,
  own: &[
    Entry { only: &["rust"], ..Entry::of::<Option<Ident>>("name") },
    Entry {
      feature: Some(Feature { name: "rand", of: "the library", on: false }),
      ..Entry::of::<Flag>("rand")
    },
  ],
  contexts: &[("rust", "Rust"), ("schema", "a schema")],
}

#[test]
fn a_word_that_is_not_there() {
  let front = Front {
    name: Some(parse_quote!(a)),
    rand: Flag(false),
  };
  assert_eq!(write_in("rust", &front).as_deref(), Ok("name = a"));
  assert_eq!(
    write_in("schema", &front).expect_err("wrong"),
    ["`name` is for Rust"]
  );
  let front = Front {
    name: None,
    rand: Flag(true),
  };
  let text = "`rand` needs the feature `rand` of the library";
  assert_eq!(write_in("rust", &front).expect_err("wrong"), [text]);
}

// `from = U`, with words that may be left out.
group! {
  From { ty: syn::Type, max: Option<u32>, on: Switch }
  main: Some(("type", <syn::Type as Value>::FORMS)),
  own: &[
    Entry::of::<syn::Type>("type"),
    Entry::of::<Option<u32>>("max"),
    Entry::of::<Switch>("on"),
  ],
}
group! {
  Plain { on: Flag }
  main: None,
  own: &[Entry::of::<Flag>("on")],
}
group! {
  Words4 { from: Option<From>, plain: Option<Plain>, list: List<From> }
  main: None,
  own: &[
    Entry::of::<Option<From>>("from"),
    Entry::of::<Option<Plain>>("plain"),
    Entry::of::<List<From>>("list"),
  ],
}

#[test]
fn the_shortest_form() {
  for (text, short) in [
    ("from(type = U)", "from = U"),
    ("from(max = 3, type = U)", "from (type = U , max = 3)"),
    ("plain", "plain"),
    ("plain()", "plain"),
    ("plain(on)", "plain (on)"),
    ("list = A, list = B", "list (A , B)"),
  ] {
    let value = read::<Words4>(text).expect("right");
    assert_eq!(write(&value).as_deref(), Ok(short));
    assert!(read::<Words4>(short).is_ok());
  }
}

#[test]
fn a_list_of_what_does_not_fit_behind_an_equals_sign() {
  let long = From {
    ty: parse_quote!(U),
    max: Some(3),
    on: Switch(None),
  };
  let value = Words4 {
    from: None,
    plain: None,
    list: List(vec![long]),
  };
  assert_eq!(
    write(&value).expect_err("wrong"),
    ["the value of `list` cannot be written"]
  );
  let short = From {
    ty: parse_quote!(U),
    max: None,
    on: Switch(None),
  };
  let value = Words4 {
    from: None,
    plain: None,
    list: List(vec![short.clone(), short]),
  };
  assert_eq!(write(&value).expect_err("wrong"), ["`U` is given twice"]);
}

#[test]
fn a_fault_shows_the_word_it_is_in() {
  let twice = || parse_quote!(a);
  group! {
    Inner { all: List<Ident> }
    main: None,
    own: &[Entry::of::<List<Ident>>("all")],
  }
  group! {
    Outer { inner: Inner }
    main: None,
    own: &[Entry::of::<Inner>("inner")],
  }
  let value = Outer {
    inner: Inner {
      all: List(vec![twice(), twice()]),
    },
  };
  let mut cx = attrix::Cx::default();
  attrix::write_group("x", &value, &mut cx);
  assert_eq!(cx.faults()[0].inside(), ["x", "inner"]);
}

/// Words with defaults, as the derive writes them: `max` is 3, and `on` is on.
#[derive(Clone, Debug)]
struct Defaults {
  max: u32,
  on: Switch,
}

impl Words for Defaults {
  const RAW: Table = Table {
    of: "Defaults",
    own: &[
      Entry {
        required: false,
        ..Entry::of::<u32>("max")
      },
      Entry::of::<Switch>("on"),
    ],
    ..Table::EMPTY
  };
  const TABLE: Table = Self::RAW.checked();
  const REQUIRED: bool = false;
  type Draft = (<u32 as Value>::Draft, <Switch as Value>::Draft);

  fn words_read(draft: &mut Self::Draft, word: p::Word<'_>, cx: &mut attrix::Cx) {
    let own = |index, word: p::Word<'_>, cx: &mut attrix::Cx| match index {
      0 => u32::value_read(&mut draft.0, word, cx),
      _ => Switch::value_read(&mut draft.1, word, cx),
    };
    p::read(&Self::TABLE, word, cx, own, |_, _, _| {});
  }

  fn words_state(draft: &Self::Draft, name: Option<&str>) -> p::State {
    let own = |index| match index {
      0 => u32::value_state(&draft.0),
      _ => Switch::value_state(&draft.1),
    };
    p::state(&Self::TABLE, name, own, |_, _| p::State::No)
  }

  fn words_finish(draft: Self::Draft, cx: &mut attrix::Cx) -> Option<Self> {
    let max = p::finish_or(draft.0, "max", cx, || 3);
    let on = p::finish_or(draft.1, "on", cx, || Switch(Some(true)));
    Some(Self { max: max?, on: on? })
  }

  fn words_write(&self, out: &mut p::Writer, cx: &mut attrix::Cx) {
    p::write_word(&Self::TABLE.own[0], &self.max, Some(&3), out, cx);
    p::write_word(
      &Self::TABLE.own[1],
      &self.on,
      Some(&Switch(Some(true))),
      out,
      cx,
    );
  }
}

#[test]
fn what_equals_its_default_is_left_out() {
  for (text, short) in [
    ("", ""),
    ("max = 3, on", ""),
    ("max = 4, on = false", "max = 4 , on = false"),
  ] {
    assert_eq!(
      write(&read::<Defaults>(text).expect("right")).as_deref(),
      Ok(short)
    );
  }
  // Nothing is written for it, and nothing means on.
  let value = Defaults {
    max: 3,
    on: Switch(None),
  };
  assert_eq!(
    write(&value).expect_err("wrong"),
    ["the value of `on` cannot be written"]
  );
}

/// `run` needs `limit`, which is 3 by default.
#[derive(Clone, Debug)]
struct Limited {
  run: Flag,
  limit: u32,
}

impl Words for Limited {
  const RAW: Table = Table {
    of: "Limited",
    own: &[
      Entry::of::<Flag>("run"),
      Entry {
        required: false,
        ..Entry::of::<u32>("limit")
      },
    ],
    rules: &[Rule {
      word: "run",
      link: Link::Needs,
      others: &["limit"],
    }],
    ..Table::EMPTY
  };
  const TABLE: Table = Self::RAW.checked();
  const REQUIRED: bool = false;
  type Draft = (<Flag as Value>::Draft, <u32 as Value>::Draft);

  fn words_read(draft: &mut Self::Draft, word: p::Word<'_>, cx: &mut attrix::Cx) {
    let own = |index, word: p::Word<'_>, cx: &mut attrix::Cx| match index {
      0 => Flag::value_read(&mut draft.0, word, cx),
      _ => u32::value_read(&mut draft.1, word, cx),
    };
    p::read(&Self::TABLE, word, cx, own, |_, _, _| {});
  }

  fn words_state(draft: &Self::Draft, name: Option<&str>) -> p::State {
    let own = |index| match index {
      0 => Flag::value_state(&draft.0),
      _ => u32::value_state(&draft.1),
    };
    p::state(&Self::TABLE, name, own, |_, _| p::State::No)
  }

  fn words_finish(draft: Self::Draft, cx: &mut attrix::Cx) -> Option<Self> {
    let state = |name: &str| Self::words_state(&draft, Some(name));
    p::rules(&Self::TABLE, state, cx);
    let run = Flag::value_finish(draft.0, "run", cx);
    let limit = p::finish_or(draft.1, "limit", cx, || 3);
    Some(Self {
      run: run?,
      limit: limit?,
    })
  }

  fn words_write(&self, out: &mut p::Writer, cx: &mut attrix::Cx) {
    p::write_word(&Self::TABLE.own[0], &self.run, None, out, cx);
    p::write_word(&Self::TABLE.own[1], &self.limit, Some(&3), out, cx);
  }
}

group! {
  Running {} { limited: Limited }
  main: None,
  own: &[],
  groups: &[Group { rename: &[("limit", "max")], ..Group::of::<Limited>("limited") }],
}

#[test]
fn a_default_that_a_rule_needs_is_written() {
  for (text, short) in [("limit = 3", ""), ("run, limit = 3", "run , limit = 3")] {
    let value = read::<Limited>(text).expect("right");
    assert_eq!(write(&value).as_deref(), Ok(short));
  }
  let value = read::<Running>("run, max = 3").expect("right");
  assert_eq!(write(&value).as_deref(), Ok("run , max = 3"));
}

group! {
  Id { id: u8, fast: Flag }
  main: None,
  own: &[Entry::of::<u8>("id"), Entry::of::<Flag>("fast")],
}
group! {
  Row {} { id: Id }
  main: None,
  own: &[],
  groups: &[Group { fix: &[("fast", "")], ..Group::of::<Id>("id") }],
  key: Some("id"),
}
group! {
  Strict { strict: Switch, warn: Flag }
  main: None,
  own: &[Entry::of::<Switch>("strict"), Entry::of::<Flag>("warn")],
  rules: &[Rule { word: "warn", link: Link::NeedsOn, others: &["strict"] }],
}
group! {
  Rows { row: attrix::Each<Row> } { strict: Strict }
  main: None,
  own: &[Entry::of::<attrix::Each<Row>>("row")],
  groups: &[Group::of::<Strict>("strict")],
}

#[test]
fn what_is_read_back_leaves_the_places_alone() {
  let mut cx = attrix::Cx::default();
  let tokens = "strict = false, warn, row(id = 1)".parse().expect("tokens");
  read_group::<Rows>("x", p::Span::call_site(), tokens, &mut cx);
  assert_eq!(cx.faults()[0].to_string(), "`warn` needs `strict = true`");
}
