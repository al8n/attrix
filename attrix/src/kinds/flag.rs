//! Words that are on, off, or not there.

use quote::quote;
use syn::LitBool;

use crate::{
  cx::Cx,
  draft::Slot,
  place::State,
  read::{Form, Value, Word},
  table::Forms,
  write::Writer,
};

/// The word alone: whether it is written. Where `x = true` has to be said, take `bool`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Flag(pub bool);

impl Value for Flag {
  const FORMS: Forms = Forms::ALONE;
  const REQUIRED: bool = false;
  type Draft = Slot<Self>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.read(word, cx, |_, _| Some(Self(true)));
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft.state()
  }

  fn value_finish(draft: Self::Draft, _: &'static str, _: &mut Cx) -> Option<Self> {
    draft.finish_or(Self(false))
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, _: &mut Cx) {
    if self.0 {
      out.alone(name);
    }
  }
}

/// A word that can be turned off: not written, on or off.
///
/// `word` and `word = true` are on, and `word = false` is off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Switch(pub Option<bool>);

impl Value for Switch {
  const FORMS: Forms = Forms::ALONE.or(Forms::EQ);
  const REQUIRED: bool = false;
  type Draft = Slot<Self>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.read(word, cx, |word, cx| match word.form {
      Form::Alone => Some(Self(Some(true))),
      _ => word.parse(cx, |input| {
        input.parse().map(|lit: LitBool| Self(Some(lit.value)))
      }),
    });
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft.state()
  }

  fn value_finish(draft: Self::Draft, _: &'static str, _: &mut Cx) -> Option<Self> {
    draft.finish_or(Self(None))
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, _: &mut Cx) {
    match self.0 {
      None => {}
      Some(true) if out.no_alone => out.eq(name, quote!(true)),
      Some(true) => out.alone(name),
      Some(false) => out.eq(name, quote!(false)),
    }
  }
}
