//! What the written code of a group calls, and the groups that attrix has itself.

use proc_macro2::TokenStream;
use syn::parse::{ParseStream, Parser};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  place::State,
  read::{Form, Value, Word, Words},
  table::{Forms, Group, Link, Step, Table},
  write::Writer,
};

/// The checked table as a reference, for a group that names it as another place.
pub fn table_of<G: Words>() -> &'static Table {
  const { &G::TABLE }
}

/// Finds whose a word is, and calls `own` or `group` with the index.
pub fn read(
  table: &'static Table,
  word: Word<'_>,
  cx: &mut Cx,
  own: impl FnOnce(usize, Word<'_>, &mut Cx),
  group: impl FnOnce(usize, Word<'_>, &mut Cx),
) {
  match table.step(word.name, Some(cx.context())) {
    Some(Step::Own(index)) => own(index, word, cx),
    Some(Step::Group(index, name)) => {
      cx.through(&table.groups[index], |cx| {
        group(index, word.named(name), cx)
      });
    }
    None => {}
  }
}

/// Of one word, or of the first that is written. Two words of one name are in no context together,
/// so at most one of them has been read.
pub fn state(
  table: &Table,
  name: Option<&str>,
  own: impl Fn(usize) -> State,
  group: impl Fn(usize, Option<&str>) -> State,
) -> State {
  let mut state = State::No;
  for (i, entry) in table.own.iter().enumerate() {
    if name.is_none_or(|name| name == entry.name) {
      state = state.first(own(i));
    }
  }
  for (i, flat) in table.groups.iter().enumerate() {
    let inner = name.map(|name| flat.inner(name));
    if inner != Some(None) {
      state = state.first(group(i, inner.flatten()));
    }
  }
  state
}

/// The value of a word with a default, which it has if it is not written.
pub fn finish_or<V: Value>(
  draft: V::Draft,
  name: &'static str,
  cx: &mut Cx,
  default: impl FnOnce() -> V,
) -> Option<V> {
  match V::value_state(&draft) {
    State::No => Some(default()),
    _ => V::value_finish(draft, name, cx),
  }
}

/// Gives a group its fixed words, and finishes it.
pub fn finish_group<G: Words>(
  group: &'static Group,
  mut draft: G::Draft,
  cx: &mut Cx,
) -> Option<G> {
  for (name, value) in group.fix {
    fix::<G>(group, &mut draft, name, value, cx);
  }
  cx.through(group, |cx| G::words_finish(draft, cx))
}

fn fix<G: Words>(
  group: &'static Group,
  draft: &mut G::Draft,
  name: &'static str,
  value: &'static str,
  cx: &mut Cx,
) {
  let context = group.context_in(Some(cx.context()));
  let Some(entry) = group.table.entry(name, context) else {
    return;
  };
  let here = cx.here();
  let fault = cx.caught(|cx| {
    let parser = |input: ParseStream<'_>| {
      let (taken, form) = match input.is_empty() {
        true => (Forms::ALONE, Form::Alone),
        false => (Forms::EQ, Form::Eq(input)),
      };
      if !entry.forms.has(taken) {
        cx.fault(&here, Part::Word, Kind::form(name, entry.forms));
        return Ok(());
      }
      let word = Word {
        name,
        written: name,
        state: State::Fixed,
        form,
      };
      cx.through(group, |cx| G::words_read(draft, word, cx));
      if !input.is_empty() {
        let kind = Kind::Value {
          text: format!("`{}` is left", input.cursor().token_stream()),
        };
        cx.fault(&here, Part::Value, kind);
        input.parse::<TokenStream>()?;
      }
      Ok(())
    };
    let read = value
      .parse()
      .map_err(syn::Error::from)
      .and_then(|value| parser.parse2(value));
    if let Err(error) = read {
      cx.fault(
        &here,
        Part::Value,
        Kind::Value {
          text: error.to_string(),
        },
      );
    }
  });
  if let Some(fault) = fault {
    let (word, value, text) = (name.to_owned(), value.to_owned(), fault.to_string());
    cx.fault(&here, Part::Word, Kind::Fix { word, value, text });
  }
}

/// Checks the rules between the words of a group, by its own names. A word that a layer above gave
/// counts as written, and is not named.
pub fn rules(table: &Table, state: impl Fn(&str) -> State, cx: &mut Cx) {
  let context = cx.context();
  for rule in table.rules.iter().filter(|rule| rule.is_in(Some(context))) {
    let word = state(rule.word);
    if word == State::No {
      continue;
    }
    for other in rule.others {
      let there = state(other);
      if there == State::No && cx.is_tried(&cx.spell(other)) {
        continue;
      }
      match rule.link {
        Link::NotWith => not_with(rule.word, &word, other, &there, cx),
        Link::Needs if there == State::No => needs(rule.word, &word, other, "", cx),
        Link::NeedsOn if there == State::No || cx.is_off(other, &there) => {
          needs(rule.word, &word, other, " = true", cx);
        }
        Link::Needs | Link::NeedsOn => {}
      }
    }
  }
}

fn not_with(word: &'static str, at: &State, other: &'static str, there: &State, cx: &mut Cx) {
  match (at, there) {
    (State::At(a), State::At(b)) => {
      let (last, word, other) = if a > b {
        (a, word, other)
      } else {
        (b, other, word)
      };
      let (word, other) = (cx.spell(word), cx.spell(other));
      cx.fault(last, Part::Word, Kind::NotWith { word, other });
    }
    (State::Fixed, State::At(written)) => {
      let word = cx.spell(other);
      cx.fault(written, Part::Word, Kind::NotHere { word });
    }
    (State::At(written), State::Fixed) => {
      let word = cx.spell(word);
      cx.fault(written, Part::Word, Kind::NotHere { word });
    }
    _ => {}
  }
}

fn needs(word: &'static str, at: &State, other: &'static str, value: &str, cx: &mut Cx) {
  let other = cx.spell(other) + value;
  match at {
    State::At(place) => {
      let word = cx.spell(word);
      cx.fault(place, Part::Word, Kind::Needs { word, other });
    }
    _ => cx.missing_as(other),
  }
}

/// No words, for a parameter that nobody uses.
impl Words for () {
  const RAW: Table = Table::EMPTY;
  const TABLE: Table = Table::EMPTY;
  const REQUIRED: bool = false;
  type Draft = ();

  fn words_read((): &mut (), _: Word<'_>, _: &mut Cx) {}

  fn words_state((): &(), _: Option<&str>) -> State {
    State::No
  }

  fn words_finish((): (), _: &mut Cx) -> Option<Self> {
    Some(())
  }

  fn words_write(&self, _: &mut Writer, _: &mut Cx) {}
}
