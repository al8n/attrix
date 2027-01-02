//! An enum: words of which one may be there.

use syn::ext::IdentExt;

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  kinds::bare_or_quoted,
  near,
  place::{Place, State},
  read::{Form, Word, Words},
  table::{Forms, Step, Table},
  write::{self, Writer},
};

/// Which variant of an enum is written. It is known by its word, or by its group.
#[derive(Clone, Default)]
pub struct Choice {
  at: Option<Taken>,
  /// A word of the user's that a layer has taken the place of.
  against: Option<(Place, String)>,
}

#[derive(Clone)]
struct Taken {
  index: usize,
  state: State,
  word: String,
}

impl Choice {
  /// Whether the word may be read. One of another variant than the first may not.
  pub fn take(&mut self, table: &Table, word: &Word<'_>, cx: &mut Cx) -> bool {
    let index = match table.step(word.name, Some(cx.context())) {
      Some(Step::Own(index)) => index,
      Some(Step::Group(index, _)) => table.own.len() + index,
      None => return false,
    };
    if let Some(old) = &self.at {
      match (&old.state, &word.state) {
        _ if old.index == index => return true,
        (State::At(place), State::Fixed) => {
          self.against = Some((place.clone(), old.word.clone()));
        }
        _ => {
          let kind = Kind::NotWith {
            word: word.written.to_owned(),
            other: old.word.clone(),
          };
          cx.fault(&word.place(cx), Part::Word, kind);
          return false;
        }
      }
    }
    self.at = Some(Taken {
      index,
      state: word.state.clone(),
      word: word.written.to_owned(),
    });
    true
  }

  /// The variant: the index of its word, or that of its group behind all words.
  pub fn finish(self, cx: &mut Cx) -> Option<usize> {
    if let Some((place, word)) = self.against {
      cx.fault(&place, Part::Word, Kind::NotHere { word });
    }
    self.at.map(|at| at.index)
  }
}

/// Says that one of the words of an enum has to be there.
pub fn one_of(table: &Table, cx: &mut Cx) {
  let words = table.words(Some(cx.context())).into_iter();
  let words = words.filter(|(_, entry)| entry.off().is_none());
  let words = words.filter_map(|(own, _)| cx.seen(own)).collect();
  cx.missing_of(words);
}

/// Reads `word = variant`, with or without quotes, for a variant that is its word alone.
pub(crate) fn short<G: Words>(draft: &mut G::Draft, word: &Word<'_>, cx: &mut Cx) -> bool {
  let read = |input: syn::parse::ParseStream<'_>| bare_or_quoted(input, syn::Ident::parse_any);
  let Some(ident) = word.parse(cx, read) else {
    return false;
  };
  let (place, name) = (word.place(cx), ident.unraw().to_string());
  let wrong = match near::entry(&G::TABLE, &name, cx) {
    Ok((entry, context)) if entry.takes(context).has(Forms::ALONE) => None,
    Ok((entry, context)) => Some(Kind::form_in(word.written, &name, entry.takes(context))),
    Err(kind) => Some(kind),
  };
  cx.open(word.written, place.clone());
  let is_right = wrong.is_none();
  if let Some(kind) = wrong {
    cx.fault_near(&place, Part::Value, kind, Some(ident.span()));
  } else {
    let alone = Word {
      name: &name,
      ident: None,
      written: &name,
      state: word.state.clone(),
      form: Form::Alone,
      joins: false,
      same: false,
    };
    G::words_read(draft, alone, cx);
  }
  cx.close();
  is_right
}

/// Writes the word of a variant. A variant of which nothing is written would be read as none.
pub fn write_variant<V: crate::read::Value>(
  entry: &'static crate::table::Entry,
  value: &V,
  out: &mut Writer,
  cx: &mut Cx,
) {
  if write::is_silent(entry.name, value, cx) {
    write::unwritten(cx.spell(entry.name), cx);
  } else {
    write::word(entry, value, None, out, cx);
  }
}

/// The same for a variant whose words stand there by themselves.
pub fn write_flat_variant<G: Words>(
  group: &'static crate::table::Group,
  value: &G,
  out: &mut Writer,
  cx: &mut Cx,
) {
  write::some(group.table.of.to_owned(), out, cx, |out, cx| {
    write::group(group, value, out, cx);
  });
}
