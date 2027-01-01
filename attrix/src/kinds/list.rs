//! A word that collects.

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  place::State,
  read::{Form, Value, Word},
  reader,
  table::Forms,
  write::{self, Writer},
};

/// `word = a`, which may be repeated, and `word(a, b)`. Both may stand together.
///
/// The same entry twice is refused. Two entries are the same if they are written in the same way,
/// so `a::B` and `B` are two. `#[attrix(allow_same)]` on the field allows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List<T>(pub Vec<T>);

impl<T> Default for List<T> {
  fn default() -> Self {
    Self(Vec::new())
  }
}

/// The entries that are read, each with its written form if it has one.
#[derive(Clone)]
pub struct Entries<T> {
  list: Vec<(T, Option<String>)>,
  state: State,
  reads: u16,
  same: bool,
}

impl<T> Default for Entries<T> {
  fn default() -> Self {
    Self {
      list: Vec::new(),
      state: State::No,
      reads: 0,
      same: false,
    }
  }
}

impl<T: Value> Entries<T> {
  fn add(&mut self, word: Word<'_>, cx: &mut Cx) {
    let place = word.place(cx);
    let mut draft = T::Draft::default();
    T::value_read(&mut draft, word, cx);
    // It has been read, so the name is in no text.
    let Some(value) = T::value_finish(draft, "", cx) else {
      return;
    };
    let text = cx
      .unheard(|cx| write::entry("", &value, cx))
      .map(|tokens| tokens.to_string());
    if let Some(word) = text.clone().filter(|_| !self.same) {
      if self.list.iter().any(|(_, old)| *old == text) {
        cx.fault(&place, Part::Value, Kind::Twice { word });
      }
    }
    self.list.push((value, text));
  }
}

impl<T: Value> Value for List<T> {
  const FORMS: Forms = {
    assert!(
      T::FORMS.has(Forms::EQ),
      "an entry of a `List` is a value that stands behind a `=`"
    );
    Forms::EQ.or(Forms::PAREN)
  };
  const REQUIRED: bool = false;
  const REPEATS: bool = true;
  const TABLES: () = T::TABLES;
  type Draft = Entries<T>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.state = std::mem::take(&mut draft.state).first(word.state.clone());
    draft.same = word.same;
    draft.reads = draft.reads.saturating_add(1);
    match word.form {
      Form::Paren(input) if input.is_empty() => {
        let kind = Kind::nothing_in(word.written);
        cx.fault(&word.place(cx), Part::Value, kind);
      }
      Form::Paren(input) => {
        reader::values(word.written, input, cx, &mut |word, cx| draft.add(word, cx));
      }
      _ => draft.add(word, cx),
    }
  }

  fn value_nth(draft: &Self::Draft) -> u16 {
    draft.reads
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft.state.clone()
  }

  fn value_finish(draft: Self::Draft, _: &'static str, _: &mut Cx) -> Option<Self> {
    Some(Self(
      draft.list.into_iter().map(|(value, _)| value).collect(),
    ))
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
    write::list(name, &self.0, false, out, cx);
  }
}
