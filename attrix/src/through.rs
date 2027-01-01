//! A value that a function of the author's makes.

use proc_macro2::TokenStream;

use crate::{
  cx::Cx,
  draft::Slot,
  fault::{Kind, Part},
  kind,
  place::State,
  read::{Value, Word},
  table::{Entry, Forms},
  write::{self, Writer},
};

/// What a function reads from the tokens behind a `=`. The written code calls it, so here it is the
/// form of the word alone.
#[derive(Clone)]
pub struct With<T>(pub T);

impl<T: Clone> With<T> {
  pub fn value(self) -> Result<T, String> {
    Ok(self.0)
  }
}

impl<T: Clone> Value for With<T> {
  const FORMS: Forms = Forms::EQ;
  type Draft = Slot<Self>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.read(word, cx, |_, _| None);
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft.state()
  }

  fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
    draft.finish(name, cx)
  }

  fn value_write(&self, name: &'static str, _: &mut Writer, cx: &mut Cx) {
    write::unwritten(cx.spell(name), cx);
  }
}

/// Tokens that a function has written.
#[derive(Clone)]
pub struct Raw(pub TokenStream);

kind!(Raw, |input| input.parse().map(Raw), |raw| raw.0.clone());

/// The value of a word whose function makes a `T` of a `V`. What the function refuses stands at the
/// value.
pub fn finish_map<V: Value, T>(
  draft: V::Draft,
  name: &'static str,
  cx: &mut Cx,
  default: Option<&dyn Fn() -> T>,
  map: fn(V) -> Result<T, String>,
) -> Option<T> {
  let state = V::value_state(&draft);
  if let (State::No, Some(default)) = (&state, default) {
    return Some(default());
  }
  let value = map(V::value_finish(draft, name, cx)?);
  let place = state.at().cloned().unwrap_or_else(|| cx.here());
  value
    .map_err(|text| cx.fault(&place, Part::Value, Kind::Value { text }))
    .ok()
}

/// For a variant that no word gives.
pub fn write_no_word(of: &str, cx: &mut Cx) {
  write::unwritten(of.to_owned(), cx);
}

/// For a value without a function that writes it.
pub fn write_none(entry: &Entry, out: &Writer, cx: &mut Cx) {
  let word = cx.spell(entry.name);
  if out.asks_for(&word) {
    write::unwritten(word, cx);
  }
}
