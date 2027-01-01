//! Which of some names a misspelled one may mean.
//!
//! attrix and its derive each have this file, since a crate of macros can give no function to
//! another one.

/// The longest name that is compared, in bytes.
const MAX: usize = 64;

/// The name that is most like `word`, if one is like it at all: for a "did you mean".
///
/// attrix says it of its words by itself. This is for the other names that a user writes, such as
/// those of the fields of an item. Of two that are equally like it, it is the first.
pub fn nearest<'a>(word: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
  let far = names
    .into_iter()
    .filter_map(|name| Some((how_far(word, name)?, name)));
  far.min_by_key(|(far, _)| *far).map(|(_, name)| name)
}

/// How far the two are from one another, if they are alike.
pub(crate) const fn how_far(word: &str, name: &str) -> Option<usize> {
  let least = if word.len() < name.len() {
    word.len()
  } else {
    name.len()
  };
  let most = if least < 6 { 1 } else { least / 3 };
  if word.len().abs_diff(name.len()) > most {
    return None;
  }
  let far = distance(word.as_bytes(), name.as_bytes());
  if far < least && far <= most {
    Some(far)
  } else {
    None
  }
}

/// How many letters have to be written, left out, changed, or swapped with the next one.
pub(crate) const fn distance(a: &[u8], b: &[u8]) -> usize {
  if a.len() > MAX || b.len() > MAX {
    return usize::MAX;
  }
  let (mut before, mut above, mut row) = ([0; MAX + 1], [0; MAX + 1], [0; MAX + 1]);
  let mut j = 0;
  while j <= b.len() {
    above[j] = j;
    j += 1;
  }
  let mut i = 0;
  while i < a.len() {
    row[0] = i + 1;
    let mut j = 0;
    while j < b.len() {
      let mut far = above[j] + (a[i] != b[j]) as usize;
      far = least(far, least(above[j + 1], row[j]) + 1);
      if i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j] {
        far = least(far, before[j - 1] + 1);
      }
      row[j + 1] = far;
      j += 1;
    }
    before = above;
    above = row;
    i += 1;
  }
  above[b.len()]
}

const fn least(a: usize, b: usize) -> usize {
  if a < b { a } else { b }
}
