//! A word of which every one stands for itself.

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  place::State,
  read::{Value, Word, Words},
  table::Forms,
  write::{self, Writer},
};

/// A word that holds a group, several times. Each of them is an entry, and none are joined.
///
/// If the group names a `key`, two entries whose key is written in the same way are refused. An
/// entry without its key is like no other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Each<G>(pub Vec<G>);

impl<G> Default for Each<G> {
  fn default() -> Self {
    Self(Vec::new())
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
  type Draft = Vec<<G as Value>::Draft>;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    let mut one = <G as Value>::Draft::default();
    G::value_read(&mut one, word, cx);
    draft.push(one);
  }

  fn value_nth(draft: &Self::Draft) -> u16 {
    u16::try_from(draft.len()).unwrap_or(u16::MAX)
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft
      .iter()
      .map(G::value_state)
      .fold(State::No, State::first)
  }

  fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
    let (mut all, mut keys) = (Vec::new(), Vec::new());
    for one in draft {
      let state = G::value_state(&one);
      let Some(value) = G::value_finish(one, name, cx) else {
        continue;
      };
      keys.push(write::key(G::TABLE.key, &value, cx));
      if let Some(word) = same_key(&keys, all.len()).cloned() {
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
      keys.push(write::key(G::TABLE.key, one, cx));
      if let Some(word) = same_key(&keys, i).cloned() {
        let here = cx.here();
        cx.fault(&here, Part::Value, Kind::Twice { word });
      }
      one.value_write(name, out, cx);
    }
  }
}
