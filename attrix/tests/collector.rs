//! The author's own errors, together with the faults of the reading.

mod common;

use attrix::{Cx, Flag, syn};
use common::*;
use p::Span;

fn texts(error: syn::Error) -> Vec<String> {
  error.into_iter().map(|error| error.to_string()).collect()
}

fn wrong(text: &str) -> syn::Error {
  syn::Error::new(Span::call_site(), text)
}

#[test]
fn all_errors_are_given_together() {
  let mut cx = Cx::default();
  let tokens = "w, w".parse().expect("tokens");
  let value = read_group::<Two<Flag>>("x", Span::call_site(), tokens, &mut cx);
  assert_eq!(cx.check(Ok(3)), Some(3));
  let mut two = wrong("one");
  two.combine(wrong("two"));
  assert_eq!(cx.check::<u8>(Err(two)), None);
  cx.add(wrong("three"));
  let error = cx.finish(value).expect_err("wrong");
  assert_eq!(
    texts(error),
    [
      "`w` is given twice",
      "it is given here first",
      "one",
      "two",
      "three"
    ]
  );
}

#[test]
fn without_attrix_words() {
  assert!(Cx::default().finish(Some(())).is_ok());
  let mut cx = Cx::default();
  cx.add(wrong("no"));
  assert_eq!(texts(cx.finish(None::<()>).expect_err("wrong")), ["no"]);
}
