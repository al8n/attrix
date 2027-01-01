//! Every kind: what it reads, what it refuses, and that what it writes is read as the same.

mod common;

use std::num::NonZero;

use attrix::{Arg, Each, Flag, Func, Given, List, Switch, Text, Value, syn};
use common::*;
use quote::ToTokens;
use syn::{Ident, Path, Type, Visibility, WherePredicate};

/// The value of the word `v`.
fn value<V: Value>(text: &str) -> Result<V, Vec<String>> {
  read::<One<V>>(text).map(|one| one.0)
}

fn wrong<V: Value>(text: &str) -> String {
  match value::<V>(text) {
    Ok(_) => panic!("`{text}` is read"),
    Err(faults) => faults.join(" | "),
  }
}

/// Reads, writes, reads and writes again; the two texts have to be the same.
fn written<V: Value>(text: &str) -> String {
  let value = |text: &str| value::<V>(text).unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
  let first = write(&One(value(text))).expect("it can be written");
  assert_eq!(
    write(&One(value(&first))).expect("it can be written"),
    first,
    "{text}"
  );
  first
}

/// What is written for a text, which differs from it by blanks alone.
#[track_caller]
fn same<V: Value>(text: &str) {
  let tokens: proc_macro2::TokenStream = text.parse().expect("tokens");
  let dense = |text: String| text.split_whitespace().collect::<String>();
  assert_eq!(dense(written::<V>(text)), dense(tokens.to_string()));
}

fn code(value: impl ToTokens) -> String {
  value.to_token_stream().to_string()
}

#[test]
fn arg_is_a_call_in_quotes_and_an_expression_without() {
  same::<Arg>("v = a::b(1)");
  for text in [
    "v = Id::new(7)",
    "v = 1..=100",
    "v = LIMITS",
    "v = \"a\".to_string()",
    "v = Point { x: 1, y: 2 }",
    "v = |a: u8, b: u8| a + b",
    "v = [1, 2]",
  ] {
    same::<Arg>(text);
  }
  assert_eq!(
    code(value::<Arg>("v = \"a::b\"").expect("right")),
    "a :: b ()"
  );
  assert_eq!(written::<Arg>("v = \"a::b\""), "v = \"a :: b\"");
  assert_eq!(
    written::<Arg>("v = \"<T as Trait>::f\""),
    "v = \"< T as Trait > :: f\""
  );
  assert!(wrong::<Arg>("v = \"two words\"").starts_with("a quoted value is a path; for text"));
}

#[test]
fn func_is_a_path_in_quotes_and_an_expression_without() {
  for text in ["v = Price::new", "v = |x: u32| Price(x + 1)", "v = make()"] {
    same::<Func>(text);
  }
  assert_eq!(
    code(value::<Func>("v = \"a::b\"").expect("right")),
    "a :: b"
  );
  assert_eq!(code(value::<Func>("v = a::b").expect("right")), "a :: b");
  assert_eq!(
    code(value::<Func>("v = |x| x").expect("right")),
    "(| x | x)"
  );
  assert_eq!(written::<Func>("v = \"a::b\""), "v = \"a :: b\"");
}

#[test]
fn text_as_an_expression_cannot_be_written() {
  let text: syn::Expr = syn::parse_quote!("make");
  let refused = "the value of `v` cannot be written";
  assert_eq!(
    write(&One(Arg::Expr(text.clone()))).expect_err("wrong"),
    [refused]
  );
  assert_eq!(write(&One(Func::Expr(text))).expect_err("wrong"), [refused]);
}

#[test]
fn syntax_means_the_same_in_quotes() {
  for text in ["v = Map<K, Vec<V>>", "v = &'static str", "v = (A, B)"] {
    same::<Type>(text);
  }
  same::<Path>("v = ::a::b");
  same::<Path>("v = crate::a");
  same::<Ident>("v = r#type");
  same::<Visibility>("v = pub(in a::b)");
  same::<WherePredicate>("v = T: Clone + Into<A>");
  assert_eq!(
    written::<Type>("v = \"Map<K, V>\""),
    written::<Type>("v = Map<K, V>")
  );
  assert_eq!(written::<Path>("v = \"a::b\""), written::<Path>("v = a::b"));
  assert_eq!(written::<Ident>("v = \"a\""), "v = a");
  assert_eq!(
    written::<Visibility>("v = \"pub(crate)\""),
    written::<Visibility>("v = pub(crate)")
  );
  assert_eq!(
    written::<WherePredicate>("v = \"T: A\""),
    written::<WherePredicate>("v = T: A")
  );
}

#[test]
fn syntax_that_cannot_be_read() {
  assert!(wrong::<Visibility>("v = crate").starts_with("expected a visibility such as"));
  assert!(wrong::<Visibility>("v = \"\"").contains("expected a visibility such as"));
  assert!(!wrong::<Ident>("v = type").is_empty());
  assert!(!wrong::<Ident>("v = \"a b\"").is_empty());
  assert_eq!(wrong::<Ident>("v = a b"), "expected `,`");
  assert_eq!(
    wrong::<WherePredicate>("v = \"T: A, U: B\""),
    "unexpected token"
  );
}

#[test]
fn a_visibility_without_tokens_is_written_as_one_with() {
  let text = write(&One(Visibility::Inherited)).expect("it can be written");
  assert_eq!(text, written::<Visibility>("v = pub(self)"));
}

#[test]
fn text_is_text() {
  same::<Text>("v = \"two words, \\\"quoted\\\"\"");
  assert_eq!(
    value::<Text>("v = r\"a\\b\"").expect("right").value(),
    "a\\b"
  );
  assert!(!wrong::<Text>("v = word").is_empty());
  assert_eq!(
    write(&One(Text::new("a"))).expect("it can be written"),
    "v = \"a\""
  );
}

#[test]
fn a_literal_with_a_suffix_lacks_a_comma() {
  let text = "a comma is missing before `const`";
  assert_eq!(wrong::<Text>("v = \"copy\"const = true"), text);
  assert_eq!(wrong::<Arg>("v = \"copy\"const"), text);
  assert_eq!(wrong::<Type>("v = \"copy\"const"), text);
}

#[test]
fn numbers() {
  same::<u32>("v = 4294967295");
  same::<i8>("v = -128");
  same::<u128>("v = 340282366920938463463374607431768211455");
  same::<NonZero<u32>>("v = 1");
  same::<NonZero<i64>>("v = -9223372036854775808");
  assert_eq!(value::<u32>("v = 0x1_0u32"), Ok(16));
  assert_eq!(
    wrong::<u32>("v = 4294967296"),
    "the number does not fit `u32`"
  );
  assert_eq!(wrong::<u8>("v = -1"), "the number does not fit `u8`");
  assert_eq!(wrong::<i8>("v = 128"), "the number does not fit `i8`");
  assert_eq!(
    wrong::<NonZero<u32>>("v = 0"),
    "the number does not fit `NonZero<u32>`"
  );
  assert_eq!(
    wrong::<u32>("v = 300u8"),
    "`300u8` is no `u32`, or a comma is missing in it"
  );
  assert_eq!(
    wrong::<u32>("v = 3skip"),
    "`3skip` is no `u32`, or a comma is missing in it"
  );
  assert_eq!(wrong::<u32>("v = 1.0"), "expected integer literal");
}

#[test]
fn a_number_that_does_not_fit_is_marked() {
  let marked = marked::<One<u8>>("#[x(v = - 300)]");
  assert_eq!(marked[0].1, "300");
}

#[test]
fn flag_and_switch() {
  same::<Flag>("v");
  assert_eq!(written::<Flag>(""), "");
  assert_eq!(wrong::<Flag>("v = true"), "write `v`");
  same::<Switch>("v");
  same::<Switch>("v = false");
  assert_eq!(written::<Switch>("v = true"), "v");
  assert_eq!(value::<Switch>(""), Ok(Switch(None)));
  assert_eq!(wrong::<Switch>("v = no"), "expected boolean literal");
  assert_eq!(wrong::<Switch>("v, v = false"), "`v` is given twice");
}

#[test]
fn option_and_box() {
  same::<Option<u8>>("v = 3");
  assert_eq!(value::<Option<u8>>(""), Ok(None));
  assert_eq!(wrong::<u8>(""), "`v` is missing in `#[x(..)]`");
  same::<Box<u8>>("v = 3");
  assert_eq!(wrong::<Box<u8>>(""), "`v` is missing in `#[x(..)]`");
  same::<Option<Box<Switch>>>("v = false");
}

#[test]
fn a_list_collects() {
  same::<List<Ident>>("v = a");
  same::<List<Ident>>("v(a, b)");
  assert_eq!(
    written::<List<Ident>>("v = a, v(b, c), v = d"),
    "v (a , b , c , d)"
  );
  assert_eq!(written::<List<Ident>>("v(a)"), "v = a");
  assert_eq!(written::<List<u8>>("v(3, 7,)"), "v (3 , 7)");
  same::<List<Type>>("v(Map<A, B>, C)");
  same::<List<WherePredicate>>("v(T: Clone, U: Copy)");
  assert_eq!(written::<List<Ident>>(""), "");
}

#[test]
fn a_list_refuses() {
  assert_eq!(wrong::<List<Ident>>("v"), "write `v = ..` or `v(..)`");
  assert_eq!(wrong::<List<Ident>>("v()"), "`v()` names nothing");
  assert_eq!(
    wrong::<List<Ident>>("v = a, v(b, \"a\")"),
    "`a` is given twice"
  );
  assert_eq!(
    marked::<One<List<u8>>>("#[x(v(1, a, 2 2, 1))]")
      .into_iter()
      .map(|(text, at, place)| format!("{text}: {at} {place}"))
      .collect::<Vec<_>>(),
    [
      "expected integer literal: a 0/0.1",
      "expected `,`: 2 0/0.2",
      "`1` is given twice: 1 0/0.3",
    ]
  );
}

// `unique(name = a, on)`
group! {
  Unique { name: Option<Ident>, on: Flag }
  main: None,
  own: &[Entry::of::<Option<Ident>>("name"), Entry::of::<Flag>("on")],
  key: Some("name"),
}
group! {
  Keyless { on: Flag }
  main: None,
  own: &[Entry::of::<Flag>("on")],
}

#[test]
fn each_stands_for_itself() {
  same::<Each<Unique>>("v(name = a), v(name = b, on), v, v(on), v(on)");
  same::<Each<Keyless>>("v(on), v(on)");
  assert_eq!(
    value::<Each<Unique>>("v(on), v, v(on)")
      .expect("right")
      .0
      .len(),
    3
  );
  assert_eq!(
    marked::<One<Each<Unique>>>("#[x(v(name = a), v(on, name = \"a\"))]"),
    [(
      "`name = a` is given twice".into(),
      "(on, name = \"a\")".into(),
      "0/1".into()
    )]
  );
}

group! {
  Node { child: Each<Node> }
  main: None,
  own: &[Entry::of::<Each<Node>>("child")],
}

#[test]
fn many_levels_of_each() {
  let text = (0..40).fold(String::new(), |inner, _| format!("child({inner})"));
  let node = read::<Node>(&text).expect("right");
  assert!(write(&node).is_ok());
}

#[test]
fn given_knows_its_place() {
  let attr: syn::Attribute = syn::parse_str::<syn::ItemStruct>("#[x(w, v = a + b)] struct S;")
    .expect("a struct")
    .attrs
    .remove(0);
  let mut cx = attrix::Cx::default();
  let read = |attrs: &[syn::Attribute], cx: &mut attrix::Cx| {
    let at = proc_macro2::Span::call_site();
    read_attributes::<Two<Given<Arg>>>(&["x"], at, attrs, cx)
      .expect("right")
      .0
  };
  let given = read(&[attr], &mut cx);
  assert_eq!(given.word.source_text().as_deref(), Some("v"));
  assert_eq!(given.span.source_text().as_deref(), Some("a"));
  assert_eq!(
    given.place.map(|place| place.to_string()).as_deref(),
    Some("0/1")
  );
  same::<Given<Arg>>("v = a + b");
  assert!(value::<Given<Flag>>("").expect("right").place.is_none());
  assert_eq!(
    write(&One(Given::from(3u8))).expect("it can be written"),
    "v = 3"
  );
}

/// `range = 1..=3`
#[derive(Clone)]
struct Range(syn::ExprRange);
attrix::kind!(Range, |input| input.parse().map(Range), |range| range
  .0
  .to_token_stream());

/// Hands its tokens on.
#[derive(Clone)]
struct Tokens(proc_macro2::TokenStream);
attrix::kind!(Tokens(..), |input| input.parse().map(Tokens), |tokens| {
  tokens.0.clone()
});

#[test]
fn kinds_of_an_author() {
  same::<Range>("v = 1..=3");
  assert!(!wrong::<Range>("v = 1").is_empty());
  same::<Tokens>("v(a = 1, b c)");
  same::<Tokens>("v()");
  assert_eq!(wrong::<Tokens>("v = 1"), "write `v(..)`");
}
