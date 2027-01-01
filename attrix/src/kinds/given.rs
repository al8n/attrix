//! A value with its place.

use proc_macro2::Span;

use crate::{
  cx::Cx,
  fault::Part,
  place::{Place, State},
  read::{Value, Word},
  table::{Forms, OtherTable},
  write::Writer,
};

/// A value, and where it was written: for an error that is found long after reading.
#[derive(Clone, Debug)]
pub struct Given<T> {
  /// The value.
  pub value: T,
  /// The word. The item, or the word around it, if the user did not write this one.
  pub word: Span,
  /// The value's first token, or all of its parentheses; for a word alone, the word.
  pub span: Span,
  /// Its place, which also is its order among the others. `None` if the user did not write it.
  pub place: Option<Place>,
}

/// A value that nobody wrote.
impl<T> From<T> for Given<T> {
  fn from(value: T) -> Self {
    let here = Span::call_site();
    Self {
      value,
      word: here,
      span: here,
      place: None,
    }
  }
}

impl<T: Value> Value for Given<T> {
  const FORMS: Forms = T::FORMS;
  const REQUIRED: bool = T::REQUIRED;
  const REPEATS: bool = T::REPEATS;
  const LISTED: bool = T::LISTED;
  const JOINS: bool = T::JOINS;
  const INSIDE: Option<OtherTable> = T::INSIDE;
  const MAIN: Option<&'static str> = T::MAIN;
  const TABLES: () = T::TABLES;
  type Draft = T::Draft;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    T::value_read(draft, word, cx);
  }

  fn value_nth(draft: &Self::Draft) -> u16 {
    T::value_nth(draft)
  }

  fn value_state(draft: &Self::Draft) -> State {
    T::value_state(draft)
  }

  fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
    let place = T::value_state(&draft).at().cloned();
    let value = T::value_finish(draft, name, cx)?;
    let at = place.clone().unwrap_or_else(|| cx.here());
    let (word, span) = (cx.span(&at, Part::Word), cx.span(&at, Part::Value));
    Some(Self {
      value,
      word,
      span,
      place,
    })
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
    self.value.value_write(name, out, cx);
  }
}
