//! Groups as they are written, and the values that cannot be.
#![allow(dead_code, unexpected_cfgs)]

mod common;

use attrix::{Attrix, Flag, List, Switch, syn};
use common::*;
use syn::{Ident, Visibility, parse_quote};

#[derive(Attrix, Clone, Debug)]
struct View {
  skip: Flag,
  vis: Option<Visibility>,
  name: Option<Ident>,
}

macro_rules! up {
  ($name:ident: $group:ty) => {
    #[derive(Attrix, Clone, Debug)]
    struct $name {
      z: Flag,
      #[attrix(flatten, hide(skip), rename(name = called), fix(vis = pub(crate)))]
      view: $group,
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
  #[derive(Attrix, Clone, Debug)]
  struct Quoted {
    #[attrix(flatten, fix(vis = "pub(crate)"))]
    view: View,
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
#[derive(Attrix, Clone, Debug)]
struct Above {
  #[attrix(flatten, rename(called = by), fix(z))]
  up: Up,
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

#[derive(Attrix, Clone, Debug)]
#[attrix(of = "the library", contexts(rust = "Rust", schema = "a schema"))]
struct Front {
  #[attrix(only(rust))]
  name: Option<Ident>,
  #[attrix(feature = "rand")]
  rand: Flag,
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
#[derive(Attrix, Clone, Debug)]
struct From {
  #[attrix(name = type, main)]
  ty: syn::Type,
  max: Option<u32>,
  on: Switch,
}
#[derive(Attrix, Clone, Debug)]
struct Plain {
  on: Flag,
}
#[derive(Attrix, Clone, Debug)]
struct Forms4 {
  from: Option<From>,
  plain: Option<Plain>,
  list: List<From>,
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
    let value = read::<Forms4>(text).expect("right");
    assert_eq!(write(&value).as_deref(), Ok(short));
    assert!(read::<Forms4>(short).is_ok());
  }
}

#[test]
fn a_list_of_what_does_not_fit_behind_an_equals_sign() {
  let long = From {
    ty: parse_quote!(U),
    max: Some(3),
    on: Switch(None),
  };
  let value = Forms4 {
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
  let value = Forms4 {
    from: None,
    plain: None,
    list: List(vec![short.clone(), short]),
  };
  assert_eq!(write(&value).expect_err("wrong"), ["`U` is given twice"]);
}

#[test]
fn a_fault_shows_the_word_it_is_in() {
  let twice = || parse_quote!(a);
  #[derive(Attrix, Clone, Debug)]
  struct Inner {
    all: List<Ident>,
  }
  #[derive(Attrix, Clone, Debug)]
  struct Outer {
    inner: Inner,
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

#[derive(Attrix, Clone, Debug)]
struct Defaults {
  #[attrix(default = 3)]
  max: u32,
  #[attrix(default = "on")]
  on: Switch,
}

fn on() -> Switch {
  Switch(Some(true))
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

#[derive(Attrix, Clone, Debug)]
struct Limited {
  #[attrix(needs(limit))]
  run: Flag,
  #[attrix(default = 3)]
  limit: u32,
}

#[derive(Attrix, Clone, Debug)]
struct Running {
  #[attrix(flatten, rename(limit = max))]
  limited: Limited,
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

#[derive(Attrix, Clone, Debug)]
struct Id {
  id: u8,
  fast: Flag,
}
#[derive(Attrix, Clone, Debug)]
#[attrix(key = id)]
struct Row {
  #[attrix(flatten, fix(fast))]
  id: Id,
}
#[derive(Attrix, Clone, Debug)]
struct Strict {
  strict: Switch,
  #[attrix(needs(strict = true))]
  warn: Flag,
}
#[derive(Attrix, Clone, Debug)]
struct Rows {
  row: attrix::Each<Row>,
  #[attrix(flatten)]
  strict: Strict,
}

#[test]
fn what_is_read_back_leaves_the_places_alone() {
  let mut cx = attrix::Cx::default();
  let tokens = "strict = false, warn, row(id = 1)".parse().expect("tokens");
  read_group::<Rows>("x", p::Span::call_site(), tokens, &mut cx);
  assert_eq!(cx.faults()[0].to_string(), "`warn` needs `strict = true`");
}

#[derive(Attrix, Clone, Debug)]
struct Shown {
  #[attrix(default = Visibility::Inherited)]
  vis: Visibility,
}

#[derive(Attrix, Clone, Debug)]
struct Asked {
  vis: Visibility,
}

#[test]
fn a_visibility_that_is_not_said() {
  let explicit = read::<Shown>("vis = pub(self)").expect("right");
  assert_eq!(write(&explicit).as_deref(), Ok("vis = pub (self)"));
  let without = read::<Shown>("").expect("right");
  assert_eq!(write(&without).as_deref(), Ok(""));
  let vis = Visibility::Inherited;
  let refused = Err(vec!["the value of `vis` cannot be written".to_owned()]);
  assert_eq!(write(&Asked { vis: vis.clone() }), refused);
  let refused = Err(vec!["the value of `v` cannot be written".to_owned()]);
  assert_eq!(write(&One(Some(vis.clone()))), refused);
  assert_eq!(write(&One(List(vec![vis]))), refused);
}
