//! Values under names that the user chooses.

use syn::{Ident, ext::IdentExt};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  place::State,
  read::{Form, Rest, Value, Word},
  reader,
  table::{Entry, Forms, OtherTable, Table},
  write::{self, Writer},
};

/// `word(READ = 1, WRITE = 2)`: names of the user's, each with a `V`, in their order. It may be
/// repeated.
///
/// A name that is there twice is refused, and `#[attrix(allow_same)]` on the field allows it. An
/// [`Ident`] has the span of its name.
///
/// On a field with `#[attrix(rest)]` it takes the words of a group that no field knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named<V>(pub Vec<(Ident, V)>);

impl<V> Default for Named<V> {
  fn default() -> Self {
    Self(Vec::new())
  }
}

/// The names that are read.
#[derive(Clone)]
pub struct Names<V> {
  list: Vec<(Ident, V)>,
  /// All of them, also those without a value.
  seen: Vec<String>,
  state: State,
  reads: u16,
}

impl<V> Default for Names<V> {
  fn default() -> Self {
    Self {
      list: Vec::new(),
      seen: Vec::new(),
      state: State::No,
      reads: 0,
    }
  }
}

impl<V: Value> Named<V> {
  /// Of no words, so that each name is the user's.
  const TABLE: Table = Table {
    rest: &[Entry::rest::<Self>("")],
    ..Table::EMPTY
  };

  fn table() -> &'static Table {
    const { &Self::TABLE }
  }
}

impl<V: Value> Value for Named<V> {
  const FORMS: Forms = Forms::PAREN;
  const REQUIRED: bool = false;
  const REPEATS: bool = true;
  const TABLES: () = V::TABLES;
  type Draft = Names<V>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.state = std::mem::take(&mut draft.state).first(word.state.clone());
    draft.reads = draft.reads.saturating_add(1);
    let Form::Paren(input) = word.form else {
      return;
    };
    if input.is_empty() {
      let kind = Kind::nothing_in(word.written);
      return cx.fault(&word.place(cx), Part::Value, kind);
    }
    reader::words(Self::table(), input, cx, &mut |mut name, cx| {
      name.same = word.same;
      Self::rest_read(draft, name, cx);
    });
  }

  fn value_nth(draft: &Self::Draft) -> u16 {
    draft.reads
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft.state.clone()
  }

  fn value_finish(draft: Self::Draft, _: &'static str, _: &mut Cx) -> Option<Self> {
    Some(Self(draft.list))
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
    write::named(name, Self::table(), out, cx, |out, cx| {
      self.rest_write(out, cx)
    });
  }
}

impl<V: Value> Rest for Named<V> {
  const ENTRY: Forms = V::FORMS;
  const AROUND: Option<OtherTable> = V::INSIDE;

  fn rest_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    let Some(ident) = word.ident else {
      return;
    };
    let ident = ident.clone();
    draft.state = std::mem::take(&mut draft.state).first(word.state.clone());
    let name = ident.unraw().to_string();
    if !word.same && draft.seen.contains(&name) {
      cx.fault(&word.place(cx), Part::Word, Kind::Twice { word: name });
      return;
    }
    draft.seen.push(name);
    let mut value = V::Draft::default();
    V::value_read(
      &mut value,
      Word {
        ident: None,
        ..word
      },
      cx,
    );
    // It has been read, so the name is in no text.
    if let Some(value) = V::value_finish(value, "", cx) {
      draft.list.push((ident, value));
    }
  }

  fn rest_write(&self, out: &mut Writer, cx: &mut Cx) {
    for (ident, value) in &self.0 {
      write::name(ident, value, out, cx);
    }
  }
}
