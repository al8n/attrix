//! A group whose word alone, or whose `= ..`, means what the author says.

use crate::{
  cx::Cx,
  draft::{Nested, twice},
  place::{Place, State},
  read::{Form, Value, Word, Words},
  write::{self, Writer},
};

/// What the word alone means.
pub type Alone<G> = Option<fn() -> G>;
/// Reads `= ..`.
pub type Eq<G> = Option<fn(syn::parse::ParseStream<'_>) -> syn::Result<G>>;

/// The draft of such a group: its words, or the value of a short form.
#[derive(Clone)]
pub struct Short<D, G> {
  nested: Nested<D>,
  state: State,
  value: Option<G>,
}

impl<D: Default, G> Default for Short<D, G> {
  fn default() -> Self {
    Self {
      nested: Nested::default(),
      state: State::No,
      value: None,
    }
  }
}

impl<D: Default + Clone, G: Words<Draft = D>> Short<D, G> {
  pub fn read(
    &mut self,
    word: Word<'_>,
    main: Option<&'static str>,
    cx: &mut Cx,
    alone: Alone<G>,
    eq: Eq<G>,
  ) {
    let is_short = match word.form {
      Form::Alone => alone.is_some(),
      Form::Eq(_) => eq.is_some(),
      Form::Paren(_) => false,
    };
    // A short form is the whole value, which nothing joins.
    if self.state != State::No || is_short && self.nested.state() != State::No {
      twice(&word, &self.state().clone(), cx);
      return cx.unheard(|cx| Self::default().read(word, main, cx, alone, eq));
    }
    if !is_short {
      return self.nested.read::<G>(word, main, cx);
    }
    self.state = word.state.clone();
    self.value = match (word.form, alone, eq) {
      (Form::Alone, Some(alone), _) => Some(alone()),
      (_, _, Some(eq)) => word.parse(cx, eq),
      _ => None,
    };
  }

  pub fn state(&self) -> State {
    match &self.state {
      State::No => self.nested.state(),
      state => state.clone(),
    }
  }

  pub fn also(&self) -> Vec<Place> {
    self.nested.also()
  }

  pub fn finish(self, name: &'static str, cx: &mut Cx) -> Option<G> {
    match self.state {
      State::No => self.nested.finish::<G>(name, cx),
      _ => self.value,
    }
  }
}

/// Writes such a group. What `= ..` means is known to the author's function alone, so that form is
/// not written if there is one.
pub fn write_short<G: Words + Value>(
  name: &'static str,
  value: &G,
  alone: Alone<G>,
  eq: Eq<G>,
  out: &mut Writer,
  cx: &mut Cx,
) {
  let inner = write::inner(name, value, cx);
  let Some(alone) = alone else {
    return write::shortest::<G>(name, &inner, true, eq.is_none(), out);
  };
  let is_it = cx.caught_in(|cx| write::inner(name, &alone(), cx).same(&inner));
  if is_it && !out.no_alone {
    out.alone(name);
  } else {
    write::shortest::<G>(name, &inner, false, eq.is_none(), out);
  }
}
