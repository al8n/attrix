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

#[test]
fn hint_stays_in_the_same_error_at_the_same_span() {
  #[derive(attrix::Attrix, Clone, Debug)]
  #[attrix(name = x)]
  struct Words {
    flag: Flag,
    setter: Flag,
  }

  let item: syn::ItemStruct =
    syn::parse_str("#[x(flag = true, seter)] struct S;").expect("a struct");
  let mut cx = Cx::default();
  let value = Words::read_attributes(item.ident.span(), &item.attrs, &mut cx);
  assert_eq!(cx.faults().len(), 2);
  cx.faults_mut()[0].set_hint("write `flag` alone");
  cx.faults_mut()[1].set_hint("to generate `set_x`, write `setter`");
  assert_eq!(cx.faults()[0].hint(), Some("write `flag` alone"));
  assert_eq!(
    cx.faults()[1].text("@", ""),
    "unknown word `seter` in `@x(..)`, did you mean `setter`? to generate `set_x`, write `setter`"
  );
  // An empty hint clears it.
  cx.faults_mut()[0].set_hint("");
  assert_eq!(cx.faults()[0].hint(), None);
  cx.faults_mut()[0].set_hint("write `flag` alone");

  let err = cx.finish(value).expect_err("wrong");
  let errors: Vec<_> = err.into_iter().collect();
  // Exactly 2 errors (one per fault), NOT 4.
  assert_eq!(errors.len(), 2);
  assert_eq!(errors[0].to_string(), "write `flag`; write `flag` alone");
  assert_eq!(errors[0].span().source_text().as_deref(), Some("flag"));
  assert_eq!(
    errors[1].to_string(),
    "unknown word `seter` in `#[x(..)]`, did you mean `setter`? to generate `set_x`, write `setter`"
  );
  assert_eq!(errors[1].span().source_text().as_deref(), Some("seter"));
}
