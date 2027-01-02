//! What is known of a word until all words are read.

use crate::{
  choice,
  cx::Cx,
  fault::{Kind, Part},
  group::table_of,
  near,
  place::{Place, State},
  read::{Form, Word, Words},
  reader,
};

/// Where a word was written that may stand several times.
#[derive(Clone, Default)]
pub struct Seen {
  state: State,
  also: Vec<Place>,
  reads: u16,
}

impl Seen {
  /// Once more.
  pub fn add(&mut self, state: &State) {
    self.reads = self.reads.saturating_add(1);
    match (&self.state, state) {
      (State::At(_), State::At(place)) => self.also.push(place.clone()),
      _ => self.state = std::mem::take(&mut self.state).first(state.clone()),
    }
  }

  /// The first.
  pub fn state(&self) -> State {
    self.state.clone()
  }

  /// The places of the others.
  pub fn also(&self) -> Vec<Place> {
    self.also.clone()
  }

  /// How many there are.
  pub fn nth(&self) -> u16 {
    self.reads
  }
}

/// Of a word that stands once.
#[derive(Clone)]
pub struct Slot<T> {
  value: Option<T>,
  state: State,
}

impl<T> Default for Slot<T> {
  fn default() -> Self {
    Self {
      value: None,
      state: State::No,
    }
  }
}

impl<T> Slot<T> {
  /// A second one is refused, and still read, so that reading goes on behind it.
  pub fn read(
    &mut self,
    word: Word<'_>,
    cx: &mut Cx,
    read: impl FnOnce(&Word<'_>, &mut Cx) -> Option<T>,
  ) {
    if self.state == State::No {
      self.state = word.state.clone();
      self.value = read(&word, cx);
    } else {
      twice(&word, &self.state, cx);
      cx.unheard(|cx| read(&word, cx));
    }
  }

  pub fn state(&self) -> State {
    self.state.clone()
  }

  /// The value of a word that has to be there.
  pub fn finish(self, name: &'static str, cx: &mut Cx) -> Option<T> {
    if self.state == State::No {
      cx.missing(name);
    }
    self.value
  }

  /// The value of a word that may be left out.
  pub fn finish_or(self, without: T) -> Option<T> {
    if self.state == State::No {
      Some(without)
    } else {
      self.value
    }
  }
}

pub(crate) fn twice(word: &Word<'_>, first: &State, cx: &mut Cx) {
  let (place, word) = (word.place(cx), word.written.to_owned());
  cx.fault_twice(&place, first.at(), Kind::Twice { word });
}

/// Of a word that holds a group. `D` is the group's own draft.
#[derive(Clone, Default)]
pub struct Nested<D> {
  /// The first, and those that have joined it.
  seen: Seen,
  written: String,
  /// What follows the word is wrong as a whole, and there is a fault for it.
  is_wrong: bool,
  draft: D,
}

impl<D: Default + Clone> Nested<D> {
  /// `main`: the word of the group that `= value` sets.
  pub fn read<G: Words<Draft = D>>(
    &mut self,
    word: Word<'_>,
    main: Option<&'static str>,
    cx: &mut Cx,
  ) {
    if self.seen.state == State::No {
      self.written = word.written.to_owned();
    } else if !word.joins {
      twice(&word, &self.seen.state, cx);
      return cx.unheard(|cx| Self::default().read::<G>(word, main, cx));
    }
    self.seen.add(&word.state);
    cx.inside(&G::TABLE, |cx| self.read_form::<G>(word, main, cx));
  }

  fn read_form<G: Words<Draft = D>>(
    &mut self,
    word: Word<'_>,
    main: Option<&'static str>,
    cx: &mut Cx,
  ) {
    let draft = &mut self.draft;
    match (word.form, main) {
      (Form::Paren(input), _) => {
        reader::words(table_of::<G>(), input, cx, &mut |word, cx| {
          G::words_read(draft, word, cx)
        });
      }
      (Form::Eq(_), Some(main)) => match near::entry(&G::TABLE, main, cx) {
        Ok(_) => G::words_read(draft, word.named(main), cx),
        Err(kind) => {
          self.is_wrong = true;
          cx.fault(&word.place(cx), Part::Word, kind);
        }
      },
      (Form::Eq(_), None) if G::TABLE.choice => {
        self.is_wrong |= !choice::short::<G>(draft, &word, cx);
      }
      // The table gives no `=` to another group without a main word.
      (Form::Eq(_), None) | (Form::Alone, _) => {}
    }
  }

  pub fn state(&self) -> State {
    self.seen.state()
  }

  pub fn also(&self) -> Vec<Place> {
    self.seen.also()
  }

  pub fn finish<G: Words<Draft = D>>(self, name: &'static str, cx: &mut Cx) -> Option<G> {
    if self.seen.state == State::No {
      cx.missing(name);
      return None;
    }
    if self.is_wrong {
      return None;
    }
    let here = cx.here();
    // What is finished as soon as it is read still stands in its own parentheses.
    let is_inside = self.seen.state.at() == Some(&here);
    if !is_inside {
      let place = self.seen.state.at().cloned().unwrap_or(here);
      cx.open(&self.written, place);
      cx.takes(table_of::<G>());
      cx.also(self.seen.also);
    }
    let value = cx.inside(&G::TABLE, |cx| G::words_finish(self.draft, cx));
    if !is_inside {
      cx.close();
    }
    value
  }
}
