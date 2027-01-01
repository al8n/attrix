//! What may be left out, and what stands in a box, in an `Rc` or in an `Arc`.

use std::{rc::Rc, sync::Arc};

use crate::{
  cx::Cx,
  place::{Place, State},
  read::{Value, Word, Words},
  table::{Forms, OtherTable, Table},
  write::{self, Writer},
};

/// `None` if the word is not written.
impl<T: Value> Value for Option<T> {
  const FORMS: Forms = T::FORMS;
  const REQUIRED: bool = false;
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
    match T::value_state(&draft) {
      State::No => Some(None),
      _ => T::value_finish(draft, name, cx).map(Some),
    }
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
    if let Some(value) = self {
      write::some(cx.spell(name), out, cx, |out, cx| {
        value.value_write(name, out, cx)
      });
    }
  }
}

/// `None` if the user wrote none of its words.
impl<G: Words> Words for Option<G> {
  const RAW: Table = G::RAW;
  const TABLE: Table = G::TABLE;
  const INNER: () = G::INNER;
  const REQUIRED: bool = false;
  type Draft = G::Draft;

  fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    G::words_read(draft, word, cx);
  }

  fn words_state(draft: &Self::Draft, name: Option<&str>) -> State {
    G::words_state(draft, name)
  }

  fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self> {
    match G::words_state(&draft, None) {
      State::At(place) => cx.because(place, |cx| G::words_finish(draft, cx)).map(Some),
      _ => {
        if cx.checks_fixes {
          G::words_finish(draft, cx);
        }
        Some(None)
      }
    }
  }

  fn words_write(&self, out: &mut Writer, cx: &mut Cx) {
    if let Some(group) = self {
      write::some(G::TABLE.of.to_owned(), out, cx, |out, cx| {
        group.words_write(out, cx)
      });
    }
  }
}

macro_rules! boxes {
  ($($ty:ident)*) => {$(
    /// What may hold itself has to be in a box, and then its draft is in one too.
    impl<T: Value> Value for $ty<T> {
      const FORMS: Forms = T::FORMS;
      const REQUIRED: bool = T::REQUIRED;
      const REPEATS: bool = T::REPEATS;
      const LISTED: bool = T::LISTED;
      const JOINS: bool = T::JOINS;
      const INSIDE: Option<OtherTable> = T::INSIDE;
      const MAIN: Option<&'static str> = T::MAIN;
      const TABLES: () = T::TABLES;
      type Draft = Option<Box<T::Draft>>;

      fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        T::value_read(draft.get_or_insert_default(), word, cx);
      }

      fn value_nth(draft: &Self::Draft) -> u16 {
        draft.as_ref().map_or(0, |draft| T::value_nth(draft))
      }

      fn value_state(draft: &Self::Draft) -> State {
        draft
          .as_ref()
          .map_or(State::No, |draft| T::value_state(draft))
      }

      fn value_also(draft: &Self::Draft) -> Vec<Place> {
        draft
          .as_ref()
          .map_or_else(Vec::new, |draft| T::value_also(draft))
      }

      fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
        T::value_finish(
          draft.map_or_else(T::Draft::default, |draft| *draft),
          name,
          cx,
        )
        .map($ty::new)
      }

      fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
        T::value_write(self, name, out, cx);
      }
    }

    /// The same words. Only the value and its draft are in a box, so that a large group takes less
    /// room in what holds it.
    impl<G: Words> Words for $ty<G> {
      const RAW: Table = G::RAW;
      const TABLE: Table = G::TABLE;
      const INNER: () = G::INNER;
      const REQUIRED: bool = G::REQUIRED;
      type Draft = Box<G::Draft>;

      fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        G::words_read(draft, word, cx);
      }

      fn words_state(draft: &Self::Draft, name: Option<&str>) -> State {
        G::words_state(draft, name)
      }

      fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self> {
        G::words_finish(*draft, cx).map($ty::new)
      }

      fn words_write(&self, out: &mut Writer, cx: &mut Cx) {
        G::words_write(self, out, cx);
      }
    }
  )*};
}

boxes!(Box Rc Arc);
