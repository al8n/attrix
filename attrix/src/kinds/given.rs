//! A value with its place.

use proc_macro2::Span;

use crate::{
  cx::Cx,
  fault::Part,
  place::{Place, State},
  read::{Value, Word, Words},
  table::{Forms, OtherTable, Table},
  write::Writer,
};

/// A value, and where it was written: for an error that is found long after reading.
///
/// `Each<Given<G>>` says it of each entry. A group that is flattened stands where the first of its
/// words does.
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
  /// The places of the others, where the word stands several times and all of them are this value.
  pub also: Vec<Place>,
}

impl<T> Given<T> {
  /// All places where it was written, in their order.
  pub fn places(&self) -> impl Iterator<Item = &Place> {
    self.place.iter().chain(&self.also)
  }

  fn at(value: T, place: Option<Place>, also: Vec<Place>, cx: &Cx) -> Self {
    let at = place.clone().unwrap_or_else(|| cx.here());
    Self {
      value,
      word: cx.span(&at, Part::Word),
      span: cx.span(&at, Part::Value),
      place,
      also,
    }
  }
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
      also: Vec::new(),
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

  fn value_also(draft: &Self::Draft) -> Vec<Place> {
    T::value_also(draft)
  }

  fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
    let (place, also) = (T::value_state(&draft), T::value_also(&draft));
    let value = T::value_finish(draft, name, cx)?;
    Some(Self::at(value, place.at().cloned(), also, cx))
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
    self.value.value_write(name, out, cx);
  }
}

impl<G: Words> Words for Given<G> {
  const RAW: Table = G::RAW;
  const TABLE: Table = G::TABLE;
  const INNER: () = G::INNER;
  const REQUIRED: bool = G::REQUIRED;
  type Draft = G::Draft;

  fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    G::words_read(draft, word, cx);
  }

  fn words_state(draft: &Self::Draft, name: Option<&str>) -> State {
    G::words_state(draft, name)
  }

  fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self> {
    let place = G::words_state(&draft, None).at().cloned();
    let value = G::words_finish(draft, cx)?;
    Some(Self::at(value, place, Vec::new(), cx))
  }

  fn words_write(&self, out: &mut Writer, cx: &mut Cx) {
    self.value.words_write(out, cx);
  }
}
