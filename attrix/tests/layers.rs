//! Groups in groups: fixed words, optional groups, and the rules between words.
#![allow(dead_code)]

mod common;

use attrix::{Attrix, Flag, check_fixes};
use common::*;

#[derive(Attrix, Clone, Debug)]
struct Conv {
  #[attrix(not_with(fn))]
  into: Flag,
  #[attrix(name = fn)]
  with: Option<Any>,
  #[attrix(name = try, needs(fn))]
  may_fail: Flag,
  strict: Option<On>,
  #[attrix(needs(strict = true))]
  error: Option<Any>,
}

macro_rules! over {
  ($name:ident: $group:ty $(, $($attrs:tt)*)?) => {
    #[derive(Attrix, Clone, Debug)]
    struct $name {
      z: Flag,
      #[attrix(flatten $(, $($attrs)*)?)]
      conv: $group,
    }
  };
}

over!(Plain: Conv);
over!(FixInto: Conv, fix(into));
over!(FixFn: Conv, fix(fn = f));
over!(FixTry: Conv, fix(try));
over!(FixError: Conv, fix(error = E));
over!(FixStrict: Conv, fix(strict = true));
over!(Renamed: Conv, rename(fn = with, try = may_fail));
over!(MaybeTry: Option<Conv>, fix(try));

#[test]
fn a_word_that_needs_another() {
  assert!(read::<Conv>("try, fn = f").is_ok());
  assert_eq!(
    marked::<Conv>("#[x(try)]"),
    [("`try` needs `fn`".into(), "try".into(), "0/0".into())]
  );
  assert_eq!(faults::<Renamed>("may_fail"), ["`may_fail` needs `with`"]);
  assert_eq!(faults::<Conv>("try, fn"), ["write `fn = ..`"]);
}

#[test]
fn a_word_that_needs_another_to_be_on() {
  assert!(read::<Conv>("error = E, strict = true").is_ok());
  assert_eq!(
    faults::<Conv>("error = E"),
    ["`error` needs `strict = true`"]
  );
  assert_eq!(
    faults::<Conv>("error = E, strict = false"),
    ["`error` needs `strict = true`"]
  );
  assert!(read::<Conv>("strict = false").is_ok());
}

#[test]
fn a_word_that_stands_beside_none() {
  let text = |word: &str, other: &str| format!("`{word}` cannot stand beside `{other}`");
  assert_eq!(
    marked::<Conv>("#[x(into, fn = f)]"),
    [(text("fn", "into"), "fn".into(), "0/1".into())]
  );
  assert_eq!(
    marked::<Conv>("#[x(fn = f, into)]"),
    [(text("into", "fn"), "into".into(), "0/1".into())]
  );
}

#[test]
fn a_fixed_word_follows_the_rules_and_is_not_named() {
  assert!(read::<FixInto>("z").expect("right").conv.into.0);
  assert_eq!(
    marked::<FixInto>("#[x(z, fn = f)]"),
    [(
      "`fn` cannot be written here".into(),
      "fn".into(),
      "0/1".into()
    )]
  );
  assert_eq!(faults::<FixFn>("into"), ["`into` cannot be written here"]);
  assert_eq!(faults::<FixTry>("z"), ["`fn` is missing in `#[x(..)]`"]);
  assert!(read::<FixTry>("fn = f").expect("right").conv.may_fail.0);
  assert_eq!(
    faults::<FixError>("strict = false"),
    ["`strict = true` is missing in `#[x(..)]`"]
  );
  assert!(read::<FixStrict>("error = E").is_ok());
}

#[test]
fn a_fixed_word_is_unknown_to_the_user() {
  assert!(faults::<FixInto>("into")[0].starts_with("unknown word `into` in `#[x(..)]`"));
}

#[test]
fn a_fixed_word_alone_does_not_make_an_optional_group() {
  assert!(read::<MaybeTry>("z").expect("right").conv.is_none());
  let conv = read::<MaybeTry>("fn = f")
    .expect("right")
    .conv
    .expect("written");
  assert!(conv.may_fail.0 && conv.with.is_some());
  assert_eq!(
    faults::<MaybeTry>("error = E")[0],
    "`fn` is missing in `#[x(..)]`, since `error` is written"
  );
}

#[derive(Attrix, Clone, Debug)]
struct Needy {
  need: Number,
  len: Option<Number>,
}
over!(Maybe: Option<Needy>, rename(need = want));

#[test]
fn an_optional_group_with_a_required_word() {
  assert!(read::<Maybe>("z").expect("right").conv.is_none());
  assert_eq!(
    marked::<Maybe>("#[x(z, len = 3)]"),
    [(
      "`want` is missing in `#[x(..)]`, since `len` is written".into(),
      "len".into(),
      "0/1".into()
    )]
  );
}

// Through two layers: a rename of a rename, and a fix of a renamed word.
over!(Upper: Renamed, rename(with = by), fix(may_fail), hide(z));

#[test]
fn two_layers() {
  let upper = read::<Upper>("by = f").expect("right");
  assert!(upper.conv.conv.may_fail.0 && upper.conv.conv.with.is_some());
  assert_eq!(faults::<Upper>("z"), ["`by` is missing in `#[x(..)]`"]);
}

#[derive(Attrix, Clone, Debug)]
struct View {
  vis: Option<Vis>,
  tag: Option<Number>,
}
over!(Junk: View, fix(vis = pub(crate) junk more));
over!(NoNumber: View, fix(tag = x));
over!(WrongForm: View, fix(tag));
over!(MaybeJunk: Option<View>, fix(vis = pub(crate) junk more));
over!(Above: Option<MaybeJunk>, hide(z));

#[test]
fn a_fixed_value_that_cannot_be_read() {
  let text = |word: &str, value: &str, why: &str| {
    format!("a mistake of this macro, and not yours: it gives `{word}` the value `{value}`: {why}")
  };
  let junk = text("vis", "pub(crate) junk more", "`junk more` is left");
  assert_eq!(faults::<Junk>("z"), std::slice::from_ref(&junk));
  assert_eq!(
    faults::<NoNumber>("z"),
    [text("tag", "x", "expected integer literal")]
  );
  assert_eq!(
    faults::<WrongForm>("z"),
    [text("tag", "", "write `tag = ..`")]
  );
  assert_eq!(faults::<MaybeJunk>("z"), std::slice::from_ref(&junk));
  // Nobody wrote a word of the group around it, so only the check sees it.
  assert!(read::<Above>("").is_ok());
  assert_eq!(check_fixes::<Above>().expect_err("wrong").to_string(), junk);
}

#[test]
fn fixes_that_can_be_read() {
  check_fixes::<FixTry>().expect("right");
  check_fixes::<Upper>().expect("right");
  check_fixes::<Needy>().expect("no fix at all");
}

#[derive(Attrix, Clone, Debug)]
struct Counted {
  enabled: Flag,
  #[attrix(default)]
  count: u8,
}

#[derive(Attrix, Clone, Debug)]
struct MayCount {
  #[attrix(flatten, rename(count = times))]
  counted: Option<Counted>,
}

#[derive(Attrix, Clone, Debug)]
struct FixCounted {
  #[attrix(flatten, fix(enabled))]
  counted: Option<Counted>,
}

/// The fixed word is that of a group below.
#[derive(Attrix, Clone, Debug)]
struct FixBelow {
  #[attrix(flatten, fix(enabled))]
  may: MayCount,
}

#[derive(Attrix, Clone, Debug)]
struct RenameAbove {
  #[attrix(flatten, rename(count = often))]
  fixed: FixCounted,
}

#[test]
fn an_optional_group_with_a_fixed_word_is_written() {
  for (text, other) in [
    ("count = 0", "times = 0"),
    ("count = 2", "times = 2"),
    ("", ""),
  ] {
    assert_eq!(
      write(&read::<FixCounted>(text).expect("right")).as_deref(),
      Ok(text)
    );
    let below = read::<FixBelow>(other).expect("right");
    assert_eq!(write(&below).as_deref(), Ok(other));
  }
  let above = read::<RenameAbove>("often = 0").expect("right");
  assert_eq!(write(&above).as_deref(), Ok("often = 0"));
  let counted = Some(Counted {
    enabled: Flag(false),
    count: 0,
  });
  let fault = "the value is without `enabled`, which this macro gives it";
  assert_eq!(write(&FixCounted { counted }), Err(vec![fault.to_owned()]));
}

#[derive(Attrix, Clone, Debug)]
struct NeedsPath {
  path: syn::Path,
}

#[derive(Attrix, Clone, Debug)]
struct MayHavePath {
  size: u8,
  #[attrix(flatten)]
  extra: Option<NeedsPath>,
}

#[derive(Attrix, Clone, Debug)]
struct SizeGiven {
  #[attrix(flatten, fix(size = 1))]
  base: MayHavePath,
}

#[derive(Attrix, Clone, Debug)]
struct HasPath {
  size: u8,
  #[attrix(flatten)]
  extra: NeedsPath,
}

#[derive(Attrix, Clone, Debug)]
struct PathMissing {
  #[attrix(flatten, fix(size = 1))]
  base: HasPath,
}

#[test]
fn what_an_optional_group_requires_is_not_required() {
  for text in ["v", "v()", "v(path = a)"] {
    assert!(read::<One<SizeGiven>>(text).is_ok(), "{text}");
  }
  assert_eq!(faults::<One<PathMissing>>("v"), ["write `v(path = ..)`"]);
}

#[derive(Attrix, Clone, Debug)]
struct Leaf {
  a: u32,
  b: u32,
  x: Flag,
  y: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct Mid {
  #[attrix(flatten, fix(a = 1), rename(b = c))]
  leaf: Leaf,
}

#[derive(Attrix, Clone, Debug)]
struct Top {
  #[attrix(flatten, fix(c = 2), rename(x = z))]
  mid: Mid,
}

#[test]
fn words_that_two_layers_fix() {
  for text in ["z", "z , y", ""] {
    let top = read::<Top>(text).expect("right");
    assert_eq!((top.mid.leaf.a, top.mid.leaf.b), (1, 2));
    assert_eq!(write(&top).as_deref(), Ok(text));
  }
  let leaf = |a, b| Leaf {
    a,
    b,
    x: Flag(true),
    y: Flag(false),
  };
  for (leaf, fault) in [
    (
      leaf(3, 2),
      "the value has another `a` than `1`, which this macro gives it",
    ),
    (
      leaf(1, 3),
      "the value has another `c` than `2`, which this macro gives it",
    ),
  ] {
    let top = Top { mid: Mid { leaf } };
    assert_eq!(write(&top), Err(vec![fault.to_owned()]));
  }
}
