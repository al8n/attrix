//! The loop over the entries: forms, ends, where it goes on, and how places are counted.

mod common;

use attrix::{Cx, Flag, Place, Words, syn};
use common::*;
use syn::parse::Parser;

group! {
  View { vis: Option<Vis>, inner: Option<Box<View>>, ty: Option<Ty> }
  main: None,
  own: &[
    Entry::of::<Option<Vis>>("vis"),
    Entry::of::<Option<Box<View>>>("inner"),
    Entry::of::<Option<Ty>>("type"),
  ],
}

group! {
  Top {
    skip: Flag, tag: Option<Number>, value: Option<Any>, ty: Option<Ty>, first: Option<First>,
    view: Option<View>, own: Option<Inner>,
  }
  main: None,
  own: &[
    Entry::of::<Flag>("skip"),
    Entry::of::<Option<Number>>("tag"),
    Entry::of::<Option<Any>>("value"),
    Entry::of::<Option<Ty>>("type"),
    Entry::of::<Option<First>>("first"),
    Entry::of::<Option<View>>("view"),
    Entry::of::<Option<Inner>>("own"),
  ],
}

group! {
  Needy { tag: Number, name: Any, from: Option<From> }
  main: None,
  own: &[
    Entry::of::<Number>("tag"),
    Entry::of::<Any>("name"),
    Entry::of::<Option<From>>("from"),
  ],
}

// `from = U` and `from(type = U, max = 3)`.
group! {
  From { ty: Ty, max: Option<Number> }
  main: Some(("type", <Ty as attrix::Value>::FORMS)),
  own: &[Entry::of::<Ty>("type"), Entry::of::<Option<Number>>("max")],
}

fn mark(text: &str, at: &str, place: &str) -> (String, String, String) {
  (text.to_owned(), at.to_owned(), place.to_owned())
}

#[test]
fn every_form() {
  let top = read::<Top>("skip, tag = 3, type = Map<K, V>, value = |a, b| (a, b), first(a), view()")
    .expect("right");
  assert!(top.skip.0 && top.ty.is_some() && top.value.is_some() && top.view.is_some());
  assert_eq!(top.tag.map(|tag| tag.0), Some(3));
  assert!(read::<Top>("").is_ok() && read::<Top>("skip,").is_ok());
}

#[test]
fn a_form_that_the_word_does_not_take() {
  assert_eq!(faults::<Top>("skip = true"), ["write `skip`"]);
  assert_eq!(faults::<Top>("tag"), ["write `tag = ..`"]);
  assert_eq!(faults::<Top>("tag(3)"), ["write `tag = ..`"]);
  assert_eq!(
    faults::<Top>("first"),
    ["write `first = ..` or `first(..)`"]
  );
  assert_eq!(faults::<Top>("view = 3"), ["write `view` or `view(..)`"]);
  assert_eq!(faults::<Top>("tag ="), ["`tag =` has no value"]);
}

#[test]
fn short_and_long() {
  let read = |text: &str| read::<Needy>(&format!("tag = 1, name = n, {text}"));
  let short = read("from = Map<K, V>")
    .expect("right")
    .from
    .expect("written");
  assert!(short.max.is_none());
  let long = read("from(type = U, max = 3)")
    .expect("right")
    .from
    .expect("written");
  assert_eq!(long.max.map(|max| max.0), Some(3));
  assert_eq!(
    read("from(max = 3)").expect_err("wrong"),
    ["`type` is missing in `#[x(from(..))]`"]
  );
  assert_eq!(
    read("from = U, from(type = U)").expect_err("wrong"),
    ["`from` is given twice"]
  );
  assert_eq!(
    read("from").expect_err("wrong"),
    ["write `from = ..` or `from(..)`"]
  );
}

#[test]
fn a_value_is_read_to_its_end() {
  assert_eq!(
    marked::<Top>("#[x(first = a b, skip)]"),
    [mark("expected `,`", "b", "0/0")]
  );
  assert_eq!(
    marked::<Top>("#[x(first(a, b = Y), skip)]"),
    [mark("nothing more was expected here", ",", "0/0")]
  );
  // The kind opens these parentheses itself, and does not look at what is left.
  assert_eq!(
    marked::<Top>("#[x(own = (a b))]"),
    [mark("unexpected token, expected `)`", "b", "0/")]
  );
}

#[test]
fn a_missing_comma() {
  assert_eq!(
    marked::<Top>("#[x(skip tag = 3)]"),
    [mark("expected `,`", "tag", "0/0")]
  );
  assert_eq!(marked::<Top>("#[x(skip[a], tag = 3)]")[0].0, "expected `,`");
  assert_eq!(
    marked::<Top>("#[x(, skip,, tag = 3)]"),
    [
      mark("there is nothing before this `,`", ",", "0/0"),
      mark("there is nothing before this `,`", ",", "0/2"),
    ]
  );
  assert_eq!(
    marked::<Top>("#[x(3, skip)]"),
    [mark("expected a word", "3", "0/0")]
  );
}

#[test]
fn reading_goes_on_behind_the_next_comma() {
  assert_eq!(
    marked::<Top>("#[x(tag = x, lenn = |a, b| a < b, tagg = Map<A, B>, first = a b)]"),
    [
      mark("expected integer literal", "x", "0/0"),
      mark(
        "unknown word `lenn` in `#[x(..)]`; it takes `skip`, `tag`, `value`, `type`, `first`, \
         `view`, `own`",
        "lenn",
        "0/1"
      ),
      mark(
        "unknown word `tagg` in `#[x(..)]`, did you mean `tag`?",
        "tagg",
        "0/2"
      ),
      mark("expected `,`", "b", "0/3"),
    ]
  );
}

#[test]
fn a_value_that_stopped_at_its_own_comma() {
  // `A` is no type argument that ends the list, so the reading stops inside of it.
  let faults = marked::<Top>("#[x(type = Map<A, 1 2>, tagg = 3)]");
  assert_eq!(faults.len(), 2, "{faults:?}");
  assert_eq!(faults[1].1, "tagg");
}

#[test]
fn a_value_that_ends_too_early() {
  let faults = marked::<Top>("#[x(tag = 3, type = Map<A, B)]");
  assert_eq!(faults.len(), 1, "{faults:?}");
  assert_eq!(faults[0].2, "0/1");
}

#[test]
fn twice_is_at_the_second() {
  assert_eq!(
    marked::<Top>("#[x(tag = 3, skip)] #[x(tag = 4)] #[x(skip)]"),
    [
      mark("`tag` is given twice", "tag", "0/2"),
      mark("`skip` is given twice", "skip", "0/3")
    ]
  );
  // The second value is read over, and its faults are not said.
  assert_eq!(
    marked::<Top>("#[x(value = 1, value = |a, b| a, view(vis = pub), view(vis = 3), skp)]")
      .iter()
      .map(|(text, _, _)| text.as_str())
      .collect::<Vec<_>>(),
    [
      "`value` is given twice",
      "`view` is given twice",
      "unknown word `skp` in `#[x(..)]`, did you mean `skip`?"
    ]
  );
}

#[test]
fn places_count_entries_across_attributes_and_levels() {
  assert_eq!(
    marked::<Top>("#[x(skip, view(inner(vs)))] #[other(a b)] #[x(view(vis = pub), nix)]")
      .into_iter()
      .map(|(_, at, place)| (at, place))
      .collect::<Vec<_>>(),
    [
      ("vs".to_owned(), "0/1.0.0".to_owned()),
      ("view".to_owned(), "0/2".to_owned()),
      ("nix".to_owned(), "0/3".to_owned()),
    ]
  );
}

#[test]
fn a_text_shows_the_way_from_the_top() {
  assert_eq!(
    faults::<Top>("view(inner(vsi = pub))"),
    ["unknown word `vsi` in `#[x(view(inner(..)))]`, did you mean `vis`?"]
  );
}

#[test]
fn two_names_of_one_attribute() {
  assert_eq!(
    marked::<Needy>("#[old_x(tag = 1)]"),
    [mark("`name` is missing in `#[old_x(..)]`", "", "0/")]
  );
  assert_eq!(marked::<Needy>("")[0].0, "`tag` is missing in `#[x(..)]`");
  assert_eq!(
    marked::<Top>("#[x(skip)] #[old_x(tga = 1)]")[0].0,
    "unknown word `tga` in `#[old_x(..)]`, did you mean `tag`?"
  );
}

#[test]
fn an_attribute_without_parentheses() {
  assert!(marked::<Top>("#[x]").is_empty());
  for source in ["#[x = 3]", "#[x[skip]]", "#[x{skip}]"] {
    assert_eq!(marked::<Top>(source)[0].0, "write `#[x(..)]`");
  }
}

#[test]
fn every_missing_word_is_named() {
  assert_eq!(
    faults::<Needy>("nam = 3"),
    [
      "unknown word `nam` in `#[x(..)]`, did you mean `name`?",
      "`tag` is missing in `#[x(..)]`",
      "`name` is missing in `#[x(..)]`",
    ]
  );
  // A word whose value is wrong is not missing.
  assert_eq!(
    faults::<Needy>("name = n, tag = x"),
    ["expected integer literal"]
  );
  // Nor is one in a form that it does not take.
  assert_eq!(faults::<Needy>("name = n, tag(3)"), ["write `tag = ..`"]);
  assert_eq!(faults::<Needy>("name = n, tag ="), ["`tag =` has no value"]);
}

fn nested(levels: usize) -> String {
  format!(
    "view({}vis = pub{})",
    "inner(".repeat(levels),
    ")".repeat(levels)
  )
}

#[test]
fn sixty_four_levels_and_no_more() {
  // The attribute's own parentheses and those of `view` are two of them.
  assert!(read::<Top>(&nested(62)).is_ok());
  assert_eq!(
    faults::<Top>(&nested(63)),
    ["too many levels of parentheses"]
  );
}

#[test]
fn a_great_many_levels() {
  // The tokens themselves are made and dropped by recursion, which needs the larger stack.
  let run = || {
    assert_eq!(
      faults::<Top>(&nested(3000)),
      ["too many levels of parentheses"]
    )
  };
  let thread = std::thread::Builder::new()
    .stack_size(64 << 20)
    .spawn(run)
    .expect("a thread");
  thread.join().expect("no panic");
}

#[test]
fn words_that_are_keywords() {
  assert!(read::<Top>("type = u8, r#type = u8").expect_err("wrong")[0].contains("twice"));
  assert!(read::<Top>("r#type = u8").expect("right").ty.is_some());
}

#[test]
fn values_from_a_macro() {
  use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
  let bare = |text: &str| -> TokenStream {
    TokenTree::Group(Group::new(Delimiter::None, text.parse().expect("tokens"))).into()
  };
  let read = |tokens: TokenStream| {
    let mut cx = Cx::default();
    let value = read_group::<Top>("x", p::Span::call_site(), tokens, &mut cx);
    cx.finish(value).map_err(|error| error.to_string())
  };
  let (number, twice, ty) = (
    bare("3"),
    TokenTree::from(Group::new(Delimiter::None, bare("4"))),
    bare("Map<A, B>"),
  );
  let mut tokens: TokenStream = "tag = ".parse().expect("tokens");
  tokens.extend(number);
  tokens.extend(", type = ".parse::<TokenStream>());
  tokens.extend(ty);
  let top = read(tokens).expect("right");
  assert!(matches!(top.ty.expect("a type").0, syn::Type::Path(_)));
  let mut tokens: TokenStream = "tag = ".parse().expect("tokens");
  tokens.extend([twice]);
  assert_eq!(read(tokens).expect("right").tag.expect("a tag").0, 4);
  let mut tokens: TokenStream = "first = ".parse().expect("tokens");
  tokens.extend(bare("a b"));
  assert_eq!(read(tokens).expect_err("wrong"), "expected `,`");
}

#[test]
fn one_cx_reads_several_items() {
  let mut cx = Cx::default();
  let attrs = syn::Attribute::parse_outer
    .parse_str("#[x(nix)]")
    .expect("an attribute");
  for _ in 0..2 {
    read_attributes::<Top>(&["x"], p::Span::call_site(), &attrs, &mut cx);
  }
  let places: Vec<_> = cx
    .faults()
    .iter()
    .map(|fault| fault.place().clone())
    .collect();
  assert_eq!(places, [Place::new(0, vec![0]), Place::new(1, vec![0])]);
  assert_eq!(cx.error().expect("two faults").into_iter().count(), 2);
}

#[test]
fn another_front_end_writes_its_own_frame() {
  let mut cx = Cx::default();
  let tokens = "view(vs)".parse().expect("tokens");
  read_group::<Top>("x", p::Span::call_site(), tokens, &mut cx);
  let fault = &cx.faults()[0];
  assert_eq!(
    fault.text("@", ""),
    "unknown word `vs` in `@x(view(..))`, did you mean `vis`?"
  );
  assert_eq!(fault.place().path(), [0, 0]);
}

/// Returns no value and says nothing.
#[derive(Clone, Debug)]
struct Silent;
impl Words for Silent {
  const RAW: Table = Table::EMPTY;
  const TABLE: Table = Table::EMPTY;
  const REQUIRED: bool = false;
  type Draft = ();
  fn words_read((): &mut (), _: p::Word<'_>, _: &mut Cx) {}
  fn words_state((): &(), _: Option<&str>) -> p::State {
    p::State::No
  }
  fn words_finish((): (), _: &mut Cx) -> Option<Self> {
    None
  }
  fn words_write(&self, _: &mut p::Writer, _: &mut Cx) {}
}

#[test]
fn no_value_and_no_fault_is_never_silent() {
  let mut cx = Cx::default();
  let value = read_group::<Silent>("x", p::Span::call_site(), Default::default(), &mut cx);
  let error = cx.finish(value).expect_err("there is no value").to_string();
  assert!(error.contains("there is no value, and no fault"), "{error}");
}
