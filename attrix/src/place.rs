//! Where a word was written.

use std::fmt;

/// The place of a word: the item whose attribute has it, and the path of indices to it.
///
/// How it is counted is a promise, since a front end that reads something else than Rust builds the
/// same paths:
///
/// - The items are counted from 0, in the order in which a [`Cx`](crate::Cx) reads them. One that is
///   read with its elements is as many items as it has, in the order of the source: itself, its
///   parameters, and then its fields, its variants, each before its own fields, or its arguments.
/// - The entries of one level are counted from 0, across all attributes of one item, and from one
///   struct to the next if several read the same item.
/// - The entries in the parentheses of a word, and the elements of a list, are one level below it.
/// - Nothing inside any other value has a place. A fault in there is at the word.
///
/// The path of the item itself is empty. It is shown as `0/2.0.1`.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
  item: u32,
  path: Vec<u32>,
}

impl Place {
  /// The place at `path` of an item.
  pub fn new(item: u32, path: Vec<u32>) -> Self {
    Self { item, path }
  }

  /// The item, by the order in which they were read.
  pub fn item(&self) -> u32 {
    self.item
  }

  /// The indices from the item to the word.
  pub fn path(&self) -> &[u32] {
    &self.path
  }

  pub(crate) fn child(&self, index: u32) -> Self {
    let mut place = self.clone();
    place.path.push(index);
    place
  }

  /// Whether it is `place`, or inside of it.
  pub(crate) fn is_in(&self, place: &Self) -> bool {
    self.item == place.item && self.path.starts_with(&place.path)
  }

  pub(crate) fn parent(&self) -> Option<Self> {
    let mut place = self.clone();
    place.path.pop().map(|_| place)
  }
}

impl fmt::Display for Place {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}/", self.item)?;
    for (i, index) in self.path.iter().enumerate() {
      let dot = if i == 0 { "" } else { "." };
      write!(f, "{dot}{index}")?;
    }
    Ok(())
  }
}

/// Whether a word was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
  /// It was not.
  #[default]
  No,
  /// The layer above gave it.
  Fixed,
  /// The user wrote it here.
  At(Place),
}

impl State {
  /// The place of a word that the user wrote.
  pub fn at(&self) -> Option<&Place> {
    match self {
      Self::At(place) => Some(place),
      _ => None,
    }
  }

  /// The one that was written first; without any, a fixed one.
  pub(crate) fn first(self, other: Self) -> Self {
    match (&self, &other) {
      (Self::At(a), Self::At(b)) if b < a => other,
      (Self::At(_), _) | (_, Self::No) => self,
      _ => other,
    }
  }
}
