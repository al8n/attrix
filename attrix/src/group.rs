//! What the written code of a group calls, and the groups that attrix has itself.

use proc_macro2::TokenStream;
use syn::parse::{ParseStream, Parser};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  place::State,
  read::{Form, Grouped, Value, Word, Words},
  table::{Forms, Group, Link, Rule, Step, Table},
  write::Writer,
};

/// The checked table as a reference, for a group that names it as another place.
pub fn table_of<G: Words>() -> &'static Table {
  const { &G::TABLE }
}

/// The same by the name of a struct whose words are in a group beside it.
pub fn table_at<G: Grouped>() -> &'static Table {
  table_of::<G::Group>()
}

/// Finds whose a word is, and calls `own` or `group` with the index.
pub fn read(
  table: &'static Table,
  mut word: Word<'_>,
  cx: &mut Cx,
  own: impl FnOnce(usize, Word<'_>, &mut Cx),
  group: impl FnOnce(usize, Word<'_>, &mut Cx),
) {
  let step = match word.ident {
    Some(_) => table.rest().map(|(step, _)| step),
    None => table.step(word.name, Some(cx.context())),
  };
  match step {
    Some(Step::Own(index)) => {
      let entry = table.own.get(index).unwrap_or_else(|| &table.rest[0]);
      (word.joins, word.same) = (entry.joins, entry.same);
      own(index, word, cx);
    }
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
  if name.is_none() && !table.rest.is_empty() {
    state = state.first(own(table.own.len()));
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

/// The same for a group that is `default` if the user writes none of its words.
pub fn finish_group_or<G: Words>(
  group: &'static Group,
  draft: G::Draft,
  cx: &mut Cx,
  default: impl FnOnce() -> G,
) -> Option<G> {
  match G::words_state(&draft, None) {
    State::No if group.fix.is_empty() => Some(default()),
    _ => finish_group(group, draft, cx),
  }
}

/// Gives the group's own word `name` the value of a layer.
pub(crate) fn fix<G: Words>(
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
  let mut read = |cx: &mut Cx| {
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
        ident: None,
        written: name,
        state: State::Fixed,
        form,
        joins: false,
        same: false,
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
  };
  // The user wrote no word of the value, so none of them has a place.
  let fault = cx.apart(|cx| cx.caught(&mut read));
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
    // What was tried and refused has its own fault.
    let is_there = |other: &'static str, cx: &Cx| match state(other) {
      State::No => cx.seen(other).is_some_and(|word| cx.is_tried(&word)),
      there => !(rule.on.contains(&other) && cx.is_off(other, &there)),
    };
    cx.noted(rule.note, |cx| match rule.link {
      Link::NotWith => {
        for other in rule.others {
          not_with(rule.word, &word, other, &state(other), cx);
        }
      }
      Link::Needs => {
        for other in rule.others {
          if !is_there(other, cx) {
            let other = needed(rule, other, cx.spell(other));
            needs(rule.word, &word, vec![other], cx);
          }
        }
      }
      Link::NeedsOne => {
        if !rule.others.iter().any(|other| is_there(other, cx)) {
          let seen = rule.others.iter().filter_map(|other| {
            let name = cx.seen(other)?;
            Some(needed(rule, other, name))
          });
          let others = seen.collect();
          needs(rule.word, &word, others, cx);
        }
      }
    });
  }
}

/// How a word is written that a rule asks for.
fn needed(rule: &Rule, other: &str, name: String) -> String {
  match rule.on.contains(&other) {
    true => name + " = true",
    false => name,
  }
}

fn not_with(word: &'static str, at: &State, other: &'static str, there: &State, cx: &mut Cx) {
  match (at, there) {
    (State::At(a), State::At(b)) => {
      let (last, first, word, other) = if a > b {
        (a, b, word, other)
      } else {
        (b, a, other, word)
      };
      let (word, other) = (cx.word_at(last, word), cx.word_at(first, other));
      cx.fault(last, Part::Word, Kind::NotWith { word, other });
    }
    (State::Fixed, State::At(written)) => {
      let word = cx.word_at(written, other);
      cx.fault(written, Part::Word, Kind::NotHere { word });
    }
    (State::At(written), State::Fixed) => {
      let word = cx.word_at(written, word);
      cx.fault(written, Part::Word, Kind::NotHere { word });
    }
    _ => {}
  }
}

fn needs(word: &'static str, at: &State, others: Vec<String>, cx: &mut Cx) {
  match at {
    State::At(place) => {
      let word = cx.word_at(place, word);
      cx.fault(place, Part::Word, Kind::Needs { word, others });
    }
    _ => cx.missing_of(others),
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
