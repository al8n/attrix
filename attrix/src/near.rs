//! What is said of a word that is not there.

use crate::{
  cx::Cx,
  fault::Kind,
  table::{Entry, Table},
};

/// The most names that a text lists.
const MAX_LIST: usize = 12;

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

/// Why a name is no word of a table in the context that is read.
fn refusal(table: &Table, word: &str, cx: &Cx) -> Kind {
  let here = Some(cx.context());
  let owned = word.to_owned();
  if let Some((new, rest)) = table.now(word, here) {
    return Kind::Renamed {
      old: owned,
      new: format!("{new}{rest}"),
    };
  }
  let other = |(other, _): &&(crate::table::OtherTable, _)| other().entry(word, None).is_some();
  if let Some((_, at)) = table.elsewhere.iter().find(other) {
    return Kind::Elsewhere {
      word: owned,
      at: (*at).to_owned(),
    };
  }
  if let Some(entry) = table.entry(word, None) {
    return Kind::Elsewhere {
      word: owned,
      at: cx.contexts_at(table, word, entry),
    };
  }
  let words = table
    .words(here)
    .into_iter()
    .filter(|(_, entry)| entry.off().is_none());
  let mut list: Vec<String> = words.map(|(name, _)| name.to_owned()).collect();
  let near = nearest(word, &list);
  if near.is_some() || list.len() > MAX_LIST {
    list.clear();
  }
  Kind::Unknown {
    word: owned,
    near,
    list,
  }
}

/// The name that is most like `word`, if one is like it at all.
fn nearest(word: &str, names: &[String]) -> Option<String> {
  let far = names.iter().map(|name| (distance(name, word), name));
  let near = far.filter(|(far, name)| {
    let len = name.chars().count().min(word.chars().count());
    *far < len && *far <= (len / 3).max(1)
  });
  near
    .min_by_key(|(far, _)| *far)
    .map(|(_, name)| name.clone())
}

/// How many letters have to be written, left out, changed, or swapped with the next one.
fn distance(a: &str, b: &str) -> usize {
  let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
  let mut before: Vec<usize> = Vec::new();
  let mut above: Vec<usize> = (0..=b.len()).collect();
  for i in 0..a.len() {
    let mut row = vec![i + 1];
    for j in 0..b.len() {
      let change = above[j] + usize::from(a[i] != b[j]);
      let mut least = change.min(above[j + 1] + 1).min(row[j] + 1);
      if i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j] {
        least = least.min(before[j - 1] + 1);
      }
      row.push(least);
    }
    before = std::mem::replace(&mut above, row);
  }
  above[b.len()]
}

#[cfg(test)]
mod tests;
