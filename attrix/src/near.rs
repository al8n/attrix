//! What is said of a word that is not there.

use crate::{
  alike::nearest,
  cx::Cx,
  fault::Kind,
  table::{Entry, Table},
};

/// The most names that a text lists.
const MAX_LIST: usize = 12;
/// The most words that a text lists, in whose parentheses a word stands.
const MAX_AROUND: usize = 3;

/// The entry of a word that can be written here, or why it cannot.
pub(crate) fn entry(table: &Table, word: &str, cx: &Cx) -> Result<&'static Entry, Kind> {
  let Some(entry) = table.entry(word, Some(cx.context())) else {
    return Err(refusal(table, word, cx));
  };
  match entry.off() {
    Some(feature) => Err(Kind::Feature {
      word: word.to_owned(),
      feature: feature.name.to_owned(),
      of: feature.of.to_owned(),
    }),
    None => Ok(entry),
  }
}

/// The same where a table may take names of the user's. `true`: the word is one.
pub(crate) fn entry_or_rest(
  table: &Table,
  word: &str,
  cx: &Cx,
) -> Result<(&'static Entry, bool), Kind> {
  let here = Some(cx.context());
  let rest = table.rest().filter(|_| table.entry(word, here).is_none());
  let Some((_, rest)) = rest else {
    return entry(table, word, cx).map(|entry| (entry, false));
  };
  if let Some(kind) = at_another_place(table, word, cx) {
    return Err(kind);
  }
  let word = word.to_owned();
  if table.withholds(&word) {
    return Err(Kind::NotHere { word });
  }
  let words = table.words(here).into_iter().map(|(name, _)| name);
  match nearest(&word, words) {
    Some(near) => Err(Kind::Like {
      word,
      near: near.to_owned(),
    }),
    None => Ok((rest, true)),
  }
}

/// Says where a word belongs that is not there in the context that is read, if a table says it.
fn at_another_place(table: &Table, word: &str, cx: &Cx) -> Option<Kind> {
  let here = Some(cx.context());
  let owned = word.to_owned();
  if let Some((new, rest)) = table.now(word, here) {
    return Some(Kind::Renamed {
      old: owned,
      new: format!("{new}{rest}"),
    });
  }
  let other = |(other, _): &&(crate::table::OtherTable, _)| other().entry(word, None).is_some();
  if let Some((_, at)) = table.elsewhere.iter().find(other) {
    return Some(Kind::Elsewhere {
      word: owned,
      at: (*at).to_owned(),
    });
  }
  let at = match table.entry(word, None) {
    Some(entry) => cx.contexts_at(table, word, entry),
    None => cx.at_another_item(word)?.to_owned(),
  };
  Some(Kind::Elsewhere { word: owned, at })
}

/// Why a name is no word of a table in the context that is read.
fn refusal(table: &Table, word: &str, cx: &Cx) -> Kind {
  if let Some(kind) = at_another_place(table, word, cx) {
    return kind;
  }
  if let Some(kind) = next_level(table, word, cx) {
    return kind;
  }
  let words = table
    .words(Some(cx.context()))
    .into_iter()
    .filter(|(_, entry)| entry.off().is_none());
  let mut list: Vec<String> = words.map(|(name, _)| name.to_owned()).collect();
  let near = nearest(word, list.iter().map(String::as_str)).map(str::to_owned);
  if near.is_some() || list.len() > MAX_LIST {
    list.clear();
  }
  Kind::Unknown {
    word: word.to_owned(),
    near,
    list,
  }
}

/// The word belongs one level up or down. `None` if it does not, or if it may be many.
fn next_level(table: &Table, word: &str, cx: &Cx) -> Option<Kind> {
  let here = Some(cx.context());
  let takes = |table: &Table| {
    let entry = table.entry(word, here);
    entry.is_some_and(|entry| entry.off().is_none())
  };
  let owned = word.to_owned();
  if let Some((table, around)) = cx.above() {
    // `x(x)` is rather `x` than two words side by side.
    if takes(table) && around != word {
      let around = around.to_owned();
      return Some(Kind::Beside {
        word: owned,
        around,
      });
    }
  }
  let words = table.words(here).into_iter();
  let words = words.filter(|(_, entry)| entry.off().is_none());
  let holds = |entry: &Entry| entry.inside.is_some_and(|inside| takes(inside()));
  let around = words.filter(|(_, entry)| holds(entry));
  let around: Vec<_> = around.map(|(name, _)| name.to_owned()).collect();
  matches!(around.len(), 1..=MAX_AROUND).then_some(Kind::Inside {
    word: owned,
    around,
  })
}

#[cfg(test)]
mod tests;
