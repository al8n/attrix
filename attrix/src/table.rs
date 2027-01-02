//! The table of a group of words, and the lookup of a word in it.

use crate::read::{Rest, Value, Words};

/// The forms that a word may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forms(u8);

impl Forms {
  /// `word`
  pub const ALONE: Self = Self(1);
  /// `word = ..`
  pub const EQ: Self = Self(2);
  /// `word(..)`
  pub const PAREN: Self = Self(4);

  /// Both sets.
  pub const fn or(self, other: Self) -> Self {
    Self(self.0 | other.0)
  }

  /// Whether all forms of `other` are in this set.
  pub const fn has(self, other: Self) -> bool {
    self.0 & other.0 == other.0
  }

  /// The forms of a group that is the value of a word. `short` is its main word's forms, if every
  /// other word of the group may be left out.
  pub const fn of_group(required: bool, short: Option<Self>) -> Self {
    let mut forms = Self::PAREN;
    if !required {
      forms = forms.or(Self::ALONE);
    }
    match short {
      Some(main) if main.has(Self::EQ) => forms.or(Self::EQ),
      _ => forms,
    }
  }
}

/// The feature that a word needs.
#[derive(Clone, Copy, Debug)]
pub struct Feature {
  pub name: &'static str,
  /// The library that has the feature.
  pub of: &'static str,
  pub on: bool,
}

/// A word.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
  pub name: &'static str,
  pub forms: Forms,
  pub required: bool,
  /// Names of earlier versions, each with what the user writes now behind the word: `(seq)` for
  /// what is now `word(seq)`. It is empty for the word alone.
  pub was: &'static [(&'static str, &'static str)],
  pub feature: Option<Feature>,
  /// The user does not write `word = ..`, which the type could read.
  pub no_eq: bool,
  /// `word` alone is refused, in all contexts (`Some(&[])`) or only in the named ones.
  pub no_alone: Option<&'static [&'static str]>,
  /// `word()` is refused, in all contexts (`Some(&[])`) or only in the named ones.
  pub no_empty: Option<&'static [&'static str]>,
  /// The words of its parentheses, if it holds a group.
  pub inside: Option<OtherTable>,
  /// Several of it are read as one.
  pub joins: bool,
  /// The same value, or the same key, may stand there twice.
  pub same: bool,
  /// The contexts that have the word. Empty: all of them.
  pub only: &'static [&'static str],
  pub doc: &'static str,
}

impl Entry {
  /// A word that holds a `V`.
  pub const fn of<V: Value>(name: &'static str) -> Self {
    Self {
      name,
      forms: V::FORMS,
      required: V::REQUIRED,
      was: &[],
      feature: None,
      no_eq: false,
      no_alone: None,
      no_empty: None,
      inside: V::INSIDE,
      joins: false,
      same: false,
      only: &[],
      doc: "",
    }
  }

  /// What a field takes that holds the words which no table knows.
  pub const fn rest<R: Rest>(name: &'static str) -> Self {
    Self {
      forms: R::ENTRY,
      required: false,
      inside: R::AROUND,
      ..Self::of::<R>(name)
    }
  }

  /// The same for a word of which several are read as one.
  #[track_caller]
  pub const fn joined<V: Value>(self) -> Self {
    assert!(
      V::JOINS,
      "`join` is for a word that holds a group, as itself, as `Option` or as `Each`"
    );
    Self {
      joins: true,
      ..self
    }
  }

  /// The same for a word that may hold equal values.
  #[track_caller]
  pub const fn same<V: Value>(self) -> Self {
    assert!(
      V::REPEATS,
      "`allow_same` is for a word that holds several, as `List` or as `Each`"
    );
    Self { same: true, ..self }
  }

  /// Whether `word` alone is refused in `context`.
  pub(crate) fn is_no_alone(&self, context: Option<&str>) -> bool {
    matches_context(self.no_alone, context)
  }

  /// Whether `word()` is refused in `context`.
  pub(crate) fn is_no_empty(&self, context: Option<&str>) -> bool {
    matches_context(self.no_empty, context)
  }

  /// The forms that the user may write in `context`.
  pub(crate) fn takes(&self, context: Option<&str>) -> Forms {
    let mut forms = self.forms.0;
    if self.no_eq {
      forms &= !Forms::EQ.0;
    }
    if self.is_no_alone(context) {
      forms &= !Forms::ALONE.0;
    }
    Forms(forms)
  }

  /// Whether the word is there in a context. `None` asks for any.
  pub(crate) fn is_in(&self, context: Option<&str>) -> bool {
    self.only.is_empty() || context.is_none_or(|context| self.only.contains(&context))
  }

  /// The feature that the word needs and that is off.
  pub(crate) fn off(&self) -> Option<Feature> {
    self.feature.filter(|feature| !feature.on)
  }
}

/// The words of another table, which stand beside a table's own.
#[derive(Clone, Copy, Debug)]
pub struct Group {
  pub name: &'static str,
  pub table: &'static Table,
  /// Words, and earlier names, that the user does not have.
  pub hide: &'static [&'static str],
  /// The group's own name, and the one that the user writes.
  pub rename: &'static [(&'static str, &'static str)],
  /// Words that the user does not have, and the values they get. The value is what stands after
  /// `=`; it is empty for the word alone.
  pub fix: &'static [(&'static str, &'static str)],
  /// None of its words has to be there, so what some of them require is not asked for.
  pub optional: bool,
  /// The one of the group's own contexts that it is read in here. `None`: that of the layer above.
  pub context: Option<&'static str>,
}

fn matches_context(restricted: Option<&[&str]>, context: Option<&str>) -> bool {
  let Some(contexts) = restricted else {
    return false;
  };
  contexts.is_empty() || context.is_some_and(|context| contexts.contains(&context))
}

impl Group {
  pub const fn of<G: Words>(name: &'static str) -> Self {
    Self {
      name,
      table: &G::TABLE,
      hide: &[],
      rename: &[],
      fix: &[],
      optional: !G::REQUIRED,
      context: None,
    }
  }

  /// The group's context where the layer above has `outer`. `None` stands for any.
  pub(crate) fn context_in<'a>(&self, outer: Option<&'a str>) -> Option<&'a str> {
    outer.map(|outer| self.context.unwrap_or(outer))
  }

  /// The group's own name for what the user writes.
  pub(crate) fn inner<'a>(&self, name: &'a str) -> Option<&'a str> {
    if let Some((own, _)) = self.rename.iter().find(|(_, new)| *new == name) {
      return Some(own);
    }
    let renamed = self.rename.iter().any(|(own, _)| *own == name);
    (!renamed && self.shows(name)).then_some(name)
  }

  /// What the user writes for the group's own name.
  pub(crate) fn outer(&self, name: &'static str) -> &'static str {
    let new = self.rename.iter().find(|(own, _)| *own == name);
    new.map_or(name, |(_, new)| new)
  }

  /// Whether the user has the word with this own name.
  pub(crate) fn shows(&self, own: &str) -> bool {
    !self.hide.contains(&own) && self.fixed(own).is_none()
  }

  /// The value that the group's own word gets.
  pub(crate) fn fixed(&self, own: &str) -> Option<&'static str> {
    let fix = self.fix.iter().find(|(name, _)| *name == own);
    fix.map(|(_, value)| *value)
  }
}

/// How the word of a rule stands to the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
  /// It needs each of them.
  Needs,
  /// It needs at least one of them.
  NeedsOne,
  /// It stands beside none of them.
  NotWith,
}

/// A rule between words of one table.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
  pub word: &'static str,
  /// The contexts that the word is there in, as its entry has them. Another entry may have the
  /// same name in the others.
  pub only: &'static [&'static str],
  pub link: Link,
  pub others: &'static [&'static str],
  /// Those of the others that count only if they do not say `= false`.
  pub on: &'static [&'static str],
  /// What the author says of it, behind the text of the fault. Empty: nothing.
  pub note: &'static str,
}

impl Rule {
  /// No rule: `Rule { word: "..", link, others: &[..], ..Rule::EMPTY }`.
  pub const EMPTY: Self = Self {
    word: "",
    only: &[],
    link: Link::Needs,
    others: &[],
    on: &[],
    note: "",
  };

  /// Whether the rule holds in a context. `None` asks for any.
  pub(crate) fn is_in(&self, context: Option<&str>) -> bool {
    self.only.is_empty() || context.is_none_or(|context| self.only.contains(&context))
  }
}

/// Gives the table of another group. A function, since two groups may name each other, and two
/// constants may not.
pub type OtherTable = fn() -> &'static Table;

/// The words that may stand together at one level.
///
/// It holds no word of what stands in the parentheses of a word: that belongs to the word's type,
/// which so may hold itself.
#[derive(Clone, Copy, Debug)]
pub struct Table {
  /// The name of the type.
  pub of: &'static str,
  pub own: &'static [Entry],
  /// What takes the words that no table knows, if there is one.
  pub rest: &'static [Entry],
  pub groups: &'static [Group],
  pub rules: &'static [Rule],
  /// Of an enum: only one of its words and groups may be there.
  pub choice: bool,
  /// The word that tells two entries of an `Each` apart.
  pub key: Option<&'static str>,
  /// Of a top group: the contexts it is read in, and how a text calls each. Empty: one, without a
  /// name.
  pub contexts: &'static [(&'static str, &'static str)],
  /// Groups that are read at other places, and how a text calls the place.
  pub elsewhere: &'static [(OtherTable, &'static str)],
}

/// Where a word of a table belongs.
pub enum Step<'a> {
  /// The index. That of what takes the rest is the next one behind all words.
  Own(usize),
  /// The group, and its own name for the word.
  Group(usize, &'a str),
}

impl Table {
  /// No words: `Table { of: "..", own: &[..], ..Table::EMPTY }`.
  pub const EMPTY: Self = Self {
    of: "()",
    own: &[],
    rest: &[],
    groups: &[],
    rules: &[],
    choice: false,
    key: None,
    contexts: &[],
    elsewhere: &[],
  };

  /// Finds whose the word is. A context of `None` stands for any.
  pub fn step<'a>(&self, name: &'a str, context: Option<&'static str>) -> Option<Step<'a>> {
    self.find(name, context).map(|(step, _, _)| step)
  }

  /// Both answers and the entry's own context, so that the way down through the groups is gone
  /// once.
  fn find<'a>(
    &self,
    name: &'a str,
    context: Option<&'static str>,
  ) -> Option<(Step<'a>, &'static Entry, Option<&'static str>)> {
    let own = |own: &Entry| own.name == name && own.is_in(context);
    if let Some(own) = self.own.iter().position(own) {
      return Some((Step::Own(own), &self.own[own], context));
    }
    self.groups.iter().enumerate().find_map(|(i, group)| {
      let name = group.inner(name)?;
      let (_, entry, context) = group.table.find(name, group.context_in(context))?;
      Some((Step::Group(i, name), entry, context))
    })
  }

  /// Finds what takes the words that no table knows.
  pub(crate) fn rest(&self) -> Option<(Step<'static>, &'static Entry)> {
    if let Some(rest) = self.rest.first() {
      return Some((Step::Own(self.own.len()), rest));
    }
    self.groups.iter().enumerate().find_map(|(i, group)| {
      let (_, rest) = group.table.rest()?;
      Some((Step::Group(i, ""), rest))
    })
  }

  /// Whether a group has the word by its own name, and the user does not.
  pub(crate) fn withholds(&self, own: &str) -> bool {
    self.groups.iter().any(|group| match group.inner(own) {
      Some(own) => group.table.withholds(own),
      None => group.table.entry(own, None).is_some() || group.table.withholds(own),
    })
  }

  /// The entry of a word, by the name that the user writes.
  pub(crate) fn entry(&self, name: &str, context: Option<&'static str>) -> Option<&'static Entry> {
    self.find(name, context).map(|(_, entry, _)| entry)
  }

  /// The entry of a word and the context in which its group is read.
  pub(crate) fn entry_in(
    &self,
    name: &str,
    context: Option<&'static str>,
  ) -> Option<(&'static Entry, Option<&'static str>)> {
    self
      .find(name, context)
      .map(|(_, entry, context)| (entry, context))
  }

  /// The contexts that a word's group is read in, if they are not those of this table.
  pub(crate) fn contexts_at(&self, name: &str) -> Option<&'static [(&'static str, &'static str)]> {
    if self.own.iter().any(|own| own.name == name) {
      return None;
    }
    self.groups.iter().find_map(|group| {
      let name = group.inner(name)?;
      group.table.entry(name, None)?;
      let names = group.context.is_some() || !group.table.contexts.is_empty();
      let own = names.then_some(group.table.contexts);
      group.table.contexts_at(name).or(own)
    })
  }

  /// What this table, or one of its groups, says of a word that another group has.
  pub(crate) fn elsewhere(&self, word: &str) -> Option<&'static str> {
    let has = |(other, _): &&(OtherTable, _)| other().entry(word, None).is_some();
    let own = self.elsewhere.iter().find(has).map(|(_, at)| *at);
    let mut groups = self.groups.iter();
    own.or_else(|| groups.find_map(|group| group.table.elsewhere(word)))
  }

  /// Every word that a user may write, in order.
  pub(crate) fn words(&self, context: Option<&str>) -> Vec<(&'static str, &'static Entry)> {
    let own = self.own.iter().filter(|own| own.is_in(context));
    let mut all: Vec<_> = own.map(|own| (own.name, own)).collect();
    for group in self.groups {
      let words = group.table.words(group.context_in(context)).into_iter();
      let shown = words.filter(|(name, _)| group.shows(name));
      all.extend(shown.map(|(name, entry)| (group.outer(name), entry)));
    }
    all
  }

  /// Required words that a user may write at this level, in order.
  pub(crate) fn required_words(
    &self,
    context: Option<&'static str>,
  ) -> Vec<(&'static str, &'static Entry, Option<&'static str>)> {
    if self.choice {
      return Vec::new();
    }
    let own = self
      .own
      .iter()
      .filter(|own| own.required && own.is_in(context));
    let mut all: Vec<_> = own.map(|own| (own.name, own, context)).collect();
    for group in self.groups.iter().filter(|group| !group.optional) {
      let words = group
        .table
        .required_words(group.context_in(context))
        .into_iter();
      let shown = words.filter(|(name, _, _)| group.shows(name));
      all.extend(shown.map(|(name, entry, ctx)| (group.outer(name), entry, ctx)));
    }
    all
  }

  /// What the user writes now for a name of an earlier version: the word, and what is behind it.
  pub(crate) fn now(
    &self,
    old: &str,
    context: Option<&str>,
  ) -> Option<(&'static str, &'static str)> {
    for own in self.own.iter().filter(|own| own.is_in(context)) {
      if let Some((_, rest)) = own.was.iter().find(|(was, _)| *was == old) {
        return Some((own.name, rest));
      }
    }
    self.groups.iter().find_map(|group| {
      let (now, rest) = group.table.now(old, group.context_in(context))?;
      let is_there = group.shows(now) && !group.hide.contains(&old);
      is_there.then(|| (group.outer(now), rest))
    })
  }

  /// The words of every context as a table for a README.
  pub fn markdown(&self) -> String {
    let mut text = String::from("| Word | |\n|---|---|\n");
    for (name, entry) in self.words(None) {
      text += &format!("| `{name}` | {} |\n", entry.doc);
    }
    text
  }
}
