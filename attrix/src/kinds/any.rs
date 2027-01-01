//! A word of which nothing is known.

use proc_macro2::TokenStream;

use crate::{
  cx::Cx,
  draft::Slot,
  place::State,
  read::{Form, Value, Word},
  reader,
  table::Forms,
  write::Writer,
};

/// What follows a word, as its tokens, whatever it is.
///
/// `#[attrix(rest)] others: Named<Any>` lets the words through that a group does not know.
#[derive(Clone, Debug)]
pub enum Any {
  /// `word`
  Alone,
  /// `word = ..`, up to the next comma.
  Eq(TokenStream),
  /// `word(..)`
  Paren(TokenStream),
}

impl Value for Any {
  const FORMS: Forms = Forms::ALONE.or(Forms::EQ).or(Forms::PAREN);
  type Draft = Slot<Self>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.read(word, cx, |word, cx| match word.form {
      Form::Alone => Some(Self::Alone),
      Form::Eq(input) => Some(Self::Eq(reader::to_comma(input))),
      Form::Paren(_) => word.parse(cx, |input| input.parse()).map(Self::Paren),
    });
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft.state()
  }

  fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
    draft.finish(name, cx)
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, _: &mut Cx) {
    match self {
      Self::Alone => out.alone(name),
      Self::Eq(value) => out.eq(name, value.clone()),
      Self::Paren(all) => out.paren(name, all.clone()),
    }
  }
}
