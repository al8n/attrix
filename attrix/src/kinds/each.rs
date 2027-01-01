//! A word of which every one stands for itself.

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  place::{Place, State},
  read::{Form, Value, Word, Words},
  reader,
  table::{Forms, OtherTable},
  write::{self, Writer},
};

/// A word that holds a group, several times. Each of them is an entry, and none are joined.
///
/// If the group names a `key`, two entries whose key is written in the same way are refused. An
/// entry without its key is like no other.
///
/// `#[attrix(allow_same)]` on the field allows two of one key.
///
/// On a field with `#[attrix(join)]` the entries without a key are read as one, and those with a key
/// stand for themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Each<G>(pub Vec<G>);

impl<G> Default for Each<G> {
  fn default() -> Self {
    Self(Vec::new())
  }
}

/// The entries that are read.
#[derive(Clone)]
pub struct Entries<D> {
  /// Each with its key as the user wrote it.
  all: Vec<(D, Option<String>)>,
  /// The one that another entry without a key joins.
  open: Option<usize>,
  same: bool,
}

impl<D> Default for Entries<D> {
  fn default() -> Self {
    Self {
      all: Vec::new(),
      open: None,
      same: false,
    }
  }
}

/// The key of an entry as the user wrote it.
fn key_in<G: Words + Value>(word: &Word<'_>) -> Option<String> {
  let key = G::TABLE.key?;
  match word.form {
    Form::Eq(input) if G::MAIN == Some(key) => {
      Some(format!("{key} = {}", reader::to_comma(&input.fork())))
    }
    Form::Paren(input) => reader::written(input, key),
    _ => None,
  }
}

/// The key that an entry shares with an earlier one.
fn same_key(keys: &[Option<String>], i: usize) -> Option<&String> {
  keys[i].as_ref().filter(|_| keys[..i].contains(&keys[i]))
}

impl<G: Words + Value> Value for Each<G> {
  const FORMS: Forms = G::FORMS;
  const REQUIRED: bool = false;
  const REPEATS: bool = true;
  const TABLES: () = G::TABLES;
  const JOINS: bool = G::JOINS;
  const INSIDE: Option<OtherTable> = G::INSIDE;
  type Draft = Entries<<G as Value>::Draft>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.same = word.same;
    let key = key_in::<G>(&word);
    if word.joins && key.is_none() {
      if let Some(open) = draft.open {
        return G::value_read(&mut draft.all[open].0, word, cx);
      }
      draft.open = Some(draft.all.len());
    }
    let mut one = <G as Value>::Draft::default();
    G::value_read(&mut one, word, cx);
    draft.all.push((one, key));
  }

  fn value_nth(draft: &Self::Draft) -> u16 {
    u16::try_from(draft.all.len()).unwrap_or(u16::MAX)
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft
      .all
      .iter()
      .map(|(one, _)| G::value_state(one))
      .fold(State::No, State::first)
  }

  fn value_also(draft: &Self::Draft) -> Vec<Place> {
    let places = |(one, _): &(<G as Value>::Draft, _)| {
      let first = G::value_state(one).at().cloned();
      first.into_iter().chain(G::value_also(one))
    };
    let mut all: Vec<_> = draft.all.iter().flat_map(places).collect();
    all.sort();
    all.into_iter().skip(1).collect()
  }

  fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
    let (mut all, mut keys, same) = (Vec::new(), Vec::new(), draft.same);
    for (one, key) in draft.all {
      let state = G::value_state(&one);
      let Some(value) = G::value_finish(one, name, cx) else {
        continue;
      };
      // Without a function that writes it, two are the same that the user wrote in the same way.
      keys.push(write::key(&value, cx).or(key));
      if let Some(word) = same_key(&keys, all.len()).filter(|_| !same).cloned() {
        let place = state.at().cloned().unwrap_or_else(|| cx.here());
        cx.fault(&place, Part::Value, Kind::Twice { word });
      }
      all.push(value);
    }
    Some(Self(all))
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
    let mut keys = Vec::new();
    for (i, one) in self.0.iter().enumerate() {
      keys.push(write::key(one, cx));
      if let Some(word) = same_key(&keys, i).filter(|_| !out.same).cloned() {
        let here = cx.here();
        cx.fault(&here, Part::Value, Kind::Twice { word });
      }
      if out.joins && keys.last() == Some(&None) && keys[..i].contains(&None) {
        let (here, word) = (cx.here(), cx.spell(name));
        cx.fault(&here, Part::Word, Kind::Twice { word });
      }
      one.value_write(name, out, cx);
    }
  }
}
