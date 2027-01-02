//! The check of a table, in a constant: what it refuses does not compile.

use crate::alike::how_far;
use crate::table::{Entry, Feature, Forms, Group, Link, Table};

/// The most words that a table may have, those of its groups and all earlier names included.
const MAX_WORDS: usize = 256;
/// The most pairs of words that the rules of a table may name, those of its groups included.
const MAX_PAIRS: usize = 128;

const fn eq(a: &str, b: &str) -> bool {
  let (a, b) = (a.as_bytes(), b.as_bytes());
  if a.len() != b.len() {
    return false;
  }
  let mut i = 0;
  while i < a.len() {
    if a[i] != b[i] {
      return false;
    }
    i += 1;
  }
  true
}

const fn is_in(name: &str, list: &[&str]) -> bool {
  let mut i = 0;
  while i < list.len() {
    if eq(name, list[i]) {
      return true;
    }
    i += 1;
  }
  false
}

/// The second of the pair that begins with `name`.
const fn second(name: &str, list: &[(&'static str, &'static str)]) -> Option<&'static str> {
  let mut i = 0;
  while i < list.len() {
    if eq(name, list[i].0) {
      return Some(list[i].1);
    }
    i += 1;
  }
  None
}

/// Whether there is a context that has both words.
const fn meet(a: &[&str], b: &[&str]) -> bool {
  let mut i = 0;
  while i < a.len() {
    if is_in(a[i], b) {
      return true;
    }
    i += 1;
  }
  a.is_empty() || b.is_empty()
}

/// A name that a user may write.
#[derive(Clone, Copy)]
struct Name {
  name: &'static str,
  /// The group it comes from. `None`: the table itself.
  from: Option<&'static Group>,
  required: bool,
  /// It is required only if another word of its group is there.
  optional: bool,
  only: &'static [&'static str],
  no_alone: &'static [&'static str],
  no_empty: &'static [&'static str],
  /// Of an earlier name: the one it has now.
  now: Option<&'static str>,
}

/// One side of a rule: a name, and the value that a layer gives it.
#[derive(Clone, Copy)]
struct Side {
  name: &'static str,
  fixed: Option<&'static str>,
}

/// Two words of a rule.
#[derive(Clone, Copy)]
struct Pair {
  word: Side,
  /// The contexts of the rule. Empty: all of them.
  only: &'static [&'static str],
  link: Link,
  other: Side,
  /// The other word may not say `= false`.
  on: bool,
  /// The same for all pairs of one `NeedsOne`.
  set: usize,
}

/// All that a table has with its groups.
struct All {
  names: [Name; MAX_WORDS],
  len: usize,
  pairs: [Pair; MAX_PAIRS],
  pairs_len: usize,
  sets: usize,
}

impl All {
  const fn new() -> Self {
    const SIDE: Side = Side {
      name: "",
      fixed: None,
    };
    let name = Name {
      name: "",
      from: None,
      required: false,
      optional: false,
      only: &[],
      no_alone: &[],
      no_empty: &[],
      now: None,
    };
    let pair = Pair {
      word: SIDE,
      only: &[],
      link: Link::Needs,
      other: SIDE,
      on: false,
      set: 0,
    };
    Self {
      names: [name; MAX_WORDS],
      len: 0,
      pairs: [pair; MAX_PAIRS],
      pairs_len: 0,
      sets: 0,
    }
  }

  /// Whether there is a word of this name, not counting earlier names.
  const fn word(&self, name: &str) -> bool {
    let mut i = 0;
    while i < self.len {
      if self.names[i].now.is_none() && eq(self.names[i].name, name) {
        return true;
      }
      i += 1;
    }
    false
  }

  /// Whether the word is there in a context.
  const fn has_in(&self, name: &str, context: &str) -> bool {
    let mut i = 0;
    while i < self.len {
      let word = &self.names[i];
      let here = word.only.is_empty() || is_in(context, word.only);
      if here && word.now.is_none() && eq(word.name, name) {
        return true;
      }
      i += 1;
    }
    false
  }

  const fn earlier(&self, name: &str) -> bool {
    let mut i = 0;
    while i < self.len {
      if self.names[i].now.is_some() && eq(self.names[i].name, name) {
        return true;
      }
      i += 1;
    }
    false
  }

  /// The word, not counting earlier names, that is most like `name`.
  const fn near(&self, name: &str) -> Option<&'static str> {
    let (mut near, mut least, mut i) = (None, usize::MAX, 0);
    while i < self.len {
      let word = &self.names[i];
      if let (Some(far), None) = (how_far(name, word.name), word.now) {
        if far < least {
          (near, least) = (Some(word.name), far);
        }
      }
      i += 1;
    }
    near
  }

  #[track_caller]
  const fn add(&mut self, table: &Table, new: Name) {
    let mut i = 0;
    while i < self.len {
      let old = &self.names[i];
      if eq(old.name, new.name) && meet(old.only, new.only) {
        clash(table, old, &new);
      }
      i += 1;
    }
    if self.len == MAX_WORDS {
      Text::new()
        .tick(table.of)
        .push(" has more words than a table may have")
        .panic();
    }
    self.names[self.len] = new;
    self.len += 1;
  }

  #[track_caller]
  const fn pair(&mut self, table: &Table, pair: Pair) {
    if self.pairs_len == MAX_PAIRS {
      Text::new()
        .tick(table.of)
        .push(" has more rules than a table may have")
        .panic();
    }
    self.pairs[self.pairs_len] = pair;
    self.pairs_len += 1;
  }
}

/// A text that is put together in a constant.
struct Text {
  bytes: [u8; 512],
  len: usize,
}

impl Text {
  const fn new() -> Self {
    Self {
      bytes: [0; 512],
      len: 0,
    }
  }

  const fn push(mut self, text: &str) -> Self {
    let text = text.as_bytes();
    // A text that does not fit is cut before it, so that no character is cut in two.
    if self.len + text.len() <= self.bytes.len() {
      let mut i = 0;
      while i < text.len() {
        self.bytes[self.len] = text[i];
        self.len += 1;
        i += 1;
      }
    }
    self
  }

  const fn tick(self, name: &str) -> Self {
    self.push("`").push(name).push("`")
  }

  const fn did_you_mean(self, near: Option<&str>) -> Self {
    match near {
      Some(near) => self.push("; did you mean ").tick(near).push("?"),
      None => self,
    }
  }

  const fn group(self, group: &Group) -> Self {
    self
      .tick(group.name)
      .push(" (")
      .tick(group.table.of)
      .push(")")
  }

  #[track_caller]
  const fn panic(&self) -> ! {
    let (text, _) = self.bytes.split_at(self.len);
    match core::str::from_utf8(text) {
      Ok(text) => panic!("{}", text),
      Err(_) => panic!("attrix: a table is wrong"),
    }
  }
}

#[track_caller]
const fn clash(table: &Table, old: &Name, new: &Name) -> ! {
  let mut text = Text::new()
    .tick(table.of)
    .push(" has the word ")
    .tick(new.name)
    .push(" twice");
  match (old.from, new.from) {
    (None, None) => {}
    (Some(old), Some(new)) if eq(old.name, new.name) => {
      text = text.push(", both from its group ").group(new);
    }
    (old, new) => {
      text = text.push(": from ");
      text = match old {
        Some(old) => text.push("its group ").group(old),
        None => text.push("itself"),
      };
      text = text.push(" and from ");
      text = match new {
        Some(new) => text.push("its group ").group(new),
        None => text.push("itself"),
      };
      text = text.push("; use `hide` or `rename` on one of them");
    }
  }
  if let Some(now) = old.now {
    text = text.push("; the first is an earlier name of ").tick(now);
  }
  if let Some(now) = new.now {
    text = text.push("; the second is an earlier name of ").tick(now);
  }
  text.panic()
}

#[track_caller]
const fn add_own(all: &mut All, table: &Table, own: &'static Entry) {
  if own.required && (own.feature.is_some() || !own.only.is_empty()) {
    // Nobody could write it where it is not there, and there is no value without it.
    let why = match own.feature {
      Some(Feature { .. }) => ", which needs a feature",
      None => ", which not every context has",
    };
    let text = Text::new()
      .tick(table.of)
      .push(" requires the word ")
      .tick(own.name)
      .push(why);
    text.push("; use `Option` or give it a default").panic();
  }
  let has_eq = own.forms.has(Forms::EQ);
  if own.no_eq && !(has_eq && (own.forms.has(Forms::ALONE) || own.forms.has(Forms::PAREN))) {
    let text = Text::new().tick(table.of).push(": `no_eq` is for a word");
    text
      .push(" that has the form `= ..` and another one, and ")
      .tick(own.name)
      .push(" has not both")
      .panic();
  }
  if own.no_empty.is_some() && !own.forms.has(Forms::PAREN) {
    let text = Text::new()
      .tick(table.of)
      .push(": `no_empty` is for a word");
    text
      .push(" that has parentheses, and ")
      .tick(own.name)
      .push(" has none")
      .panic();
  }
  let has_other = has_eq && !own.no_eq || own.forms.has(Forms::PAREN);
  if own.no_alone.is_some() && !(own.forms.has(Forms::ALONE) && has_other) {
    let text = Text::new()
      .tick(table.of)
      .push(": `no_alone` is for a word");
    text
      .push(" that can stand alone and has another form, and ")
      .tick(own.name)
      .push(" has not both")
      .panic();
  }
  let (required, only) = (own.required, own.only);
  let no_alone = match own.no_alone {
    Some(contexts) => contexts,
    None => &[],
  };
  let no_empty = match own.no_empty {
    Some(contexts) => contexts,
    None => &[],
  };
  all.add(
    table,
    Name {
      name: own.name,
      from: None,
      required,
      optional: false,
      only,
      no_alone,
      no_empty,
      now: None,
    },
  );
  let mut i = 0;
  while i < own.was.len() {
    let now = Some(own.name);
    all.add(
      table,
      Name {
        name: own.was[i].0,
        from: None,
        required: false,
        optional: false,
        only,
        no_alone: &[],
        no_empty: &[],
        now,
      },
    );
    i += 1;
  }
}

/// Each name in `hide`, `rename` and `fix` is a word of the group, and is there once.
#[track_caller]
const fn check_lists(table: &Table, group: &Group, inner: &All) {
  let (hide, rename, fix) = (group.hide, group.rename, group.fix);
  let all = hide.len() + rename.len() + fix.len();
  let mut i = 0;
  while i < all {
    let (what, name) = nth(group, i);
    if !inner.word(name) && !(i < hide.len() && inner.earlier(name)) {
      let text = Text::new()
        .tick(table.of)
        .push(": ")
        .tick(what)
        .push(" names the word ")
        .tick(name);
      text
        .push(", which the group ")
        .group(group)
        .push(" does not have")
        .did_you_mean(inner.near(name))
        .panic();
    }
    if let Some(context) = group.context {
      // A word that is not there could not be given its value.
      if i >= hide.len() + rename.len() && !inner.has_in(name, context) {
        let text = Text::new()
          .tick(table.of)
          .push(": `fix` names the word ")
          .tick(name);
        text
          .push(", which the group ")
          .group(group)
          .push(" does not have in the context ")
          .tick(context)
          .panic();
      }
    }
    let mut j = 0;
    while j < i {
      if eq(nth(group, j).1, name) {
        let text = Text::new()
          .tick(table.of)
          .push(" names the word ")
          .tick(name);
        text
          .push(" of its group ")
          .group(group)
          .push(" twice in `hide`, `rename` and `fix`")
          .panic();
      }
      j += 1;
    }
    i += 1;
  }
}

const fn nth(group: &Group, i: usize) -> (&'static str, &'static str) {
  let (hide, rename) = (group.hide.len(), group.rename.len());
  if i < hide {
    ("hide", group.hide[i])
  } else if i < hide + rename {
    ("rename", group.rename[i - hide].0)
  } else {
    ("fix", group.fix[i - hide - rename].0)
  }
}

#[track_caller]
const fn add_group(all: &mut All, table: &Table, group: &'static Group) {
  let inner = collect(group.table);
  if let Some(context) = group.context {
    if second(context, group.table.contexts).is_none() {
      let text = Text::new()
        .tick(table.of)
        .push(" reads its group ")
        .group(group);
      text
        .push(" in the context ")
        .tick(context)
        .push(", which that does not name")
        .panic();
    }
  }
  check_lists(table, group, &inner);
  let mut i = 0;
  while i < inner.len {
    let mut name = inner.names[i];
    i += 1;
    let word = match name.now {
      Some(now) => now,
      None => name.name,
    };
    if let Some(context) = group.context {
      if !name.only.is_empty() && !is_in(context, name.only) {
        continue;
      }
      name.only = &[];
      name.no_alone = &[];
      name.no_empty = &[];
    }
    if is_in(name.name, group.hide) {
      if name.required {
        let text = Text::new()
          .tick(table.of)
          .push(" hides the word ")
          .tick(word);
        let text = text.push(" of its group ").group(group);
        text
          .push(", which requires it; use `fix` and give a value")
          .panic();
      }
      continue;
    }
    // An earlier name goes with its word.
    if is_in(word, group.hide) || second(word, group.fix).is_some() {
      continue;
    }
    if let Some(new) = second(word, group.rename) {
      if name.now.is_some() {
        name.now = Some(new);
      } else {
        name.name = new;
      }
    }
    name.from = Some(group);
    name.optional = name.optional || group.optional;
    all.add(table, name);
  }
  let mut i = 0;
  while i < inner.pairs_len {
    if let Some(mut pair) = seen_from_above(table, group, &inner, inner.pairs[i]) {
      pair.set += all.sets;
      all.pair(table, pair);
    }
    i += 1;
  }
  all.sets += inner.sets;
}

/// Whether the second word of a pair can still be there as the pair asks for it.
const fn can_be_there(group: &Group, pair: &Pair) -> bool {
  let other = side(group, pair.other);
  match other.fixed {
    Some(value) => !(pair.on && eq(value, "false")),
    None => !is_in(pair.other.name, group.hide),
  }
}

/// A rule of a group as the layer above has it, if it can still be broken there.
#[track_caller]
const fn seen_from_above(
  table: &Table,
  group: &Group,
  inner: &All,
  mut pair: Pair,
) -> Option<Pair> {
  if let Some(context) = group.context {
    if !pair.only.is_empty() && !is_in(context, pair.only) {
      return None;
    }
    pair.only = &[];
  }
  let hidden = pair.other.fixed.is_none() && is_in(pair.other.name, group.hide);
  if pair.word.fixed.is_none() && is_in(pair.word.name, group.hide) {
    return None;
  }
  if matches!(pair.link, Link::NeedsOne) && !can_be_there(group, &pair) {
    let mut i = 0;
    while i < inner.pairs_len {
      let other = &inner.pairs[i];
      if matches!(other.link, Link::NeedsOne) && other.set == pair.set && can_be_there(group, other)
      {
        return None;
      }
      i += 1;
    }
    let text = Text::new()
      .tick(table.of)
      .push(" leaves no word of its group ")
      .group(group)
      .push(" that ");
    text
      .tick(pair.word.name)
      .push(" needs one of; hide that too")
      .panic();
  }
  if hidden {
    if matches!(pair.link, Link::NotWith) {
      return None;
    }
    let text = Text::new()
      .tick(table.of)
      .push(" hides the word ")
      .tick(pair.other.name);
    let text = text.push(" of its group ").group(group).push(", which ");
    text
      .tick(pair.word.name)
      .push(" needs; hide that too, or use `fix`")
      .panic();
  }
  pair.word = side(group, pair.word);
  pair.other = side(group, pair.other);
  let off = match pair.other.fixed {
    Some(value) => eq(value, "false"),
    None => false,
  };
  let broken = match pair.link {
    Link::NotWith => pair.word.fixed.is_some() && pair.other.fixed.is_some(),
    Link::Needs => pair.on && off,
    Link::NeedsOne => false,
  };
  if broken {
    let text = Text::new()
      .tick(table.of)
      .push(" gives a value to ")
      .tick(pair.other.name);
    let text = text.push(" that the rule of ").tick(pair.word.name);
    text
      .push(" in its group ")
      .group(group)
      .push(" does not allow")
      .panic();
  }
  Some(pair)
}

const fn side(group: &Group, side: Side) -> Side {
  if side.fixed.is_some() {
    return side;
  }
  let fixed = second(side.name, group.fix);
  let name = match second(side.name, group.rename) {
    Some(new) => new,
    None => side.name,
  };
  Side { name, fixed }
}

#[track_caller]
const fn add_rules(all: &mut All, table: &Table) {
  let mut i = 0;
  while i < table.rules.len() {
    let rule = &table.rules[i];
    i += 1;
    if !all.word(rule.word) {
      Text::new()
        .tick(table.of)
        .push(" has a rule of the word ")
        .tick(rule.word)
        .push(", which is no word of it")
        .did_you_mean(all.near(rule.word))
        .panic();
    }
    let mut j = 0;
    while j < rule.others.len() {
      let other = rule.others[j];
      j += 1;
      if !all.word(other) {
        let text = Text::new()
          .tick(table.of)
          .push(": a rule of the word ")
          .tick(rule.word);
        text
          .push(" names ")
          .tick(other)
          .push(", which is no word of it")
          .did_you_mean(all.near(other))
          .panic();
      }
      let word = Side {
        name: rule.word,
        fixed: None,
      };
      let other = Side {
        name: other,
        fixed: None,
      };
      all.pair(
        table,
        Pair {
          word,
          only: rule.only,
          link: rule.link,
          other,
          on: is_in(rule.others[j - 1], rule.on),
          set: all.sets,
        },
      );
    }
    all.sets += 1;
  }
}

#[track_caller]
const fn collect(table: &Table) -> All {
  let mut all = All::new();
  let mut i = 0;
  while i < table.own.len() {
    add_own(&mut all, table, &table.own[i]);
    i += 1;
  }
  let mut i = 0;
  while i < table.groups.len() {
    add_group(&mut all, table, &table.groups[i]);
    i += 1;
  }
  add_rules(&mut all, table);
  let rests = rests(table);
  if rests > 1 {
    Text::new()
      .tick(table.of)
      .push(" has two fields with `rest`, its groups counted in")
      .panic();
  }
  if rests > 0 && table.choice {
    Text::new()
      .tick(table.of)
      .push(" is an enum, and none of its groups may have a field with `rest`")
      .panic();
  }
  if let Some(key) = table.key {
    if !all.word(key) {
      let text = Text::new().tick(table.of).push(": `key` names ").tick(key);
      text
        .push(", which is no word of it")
        .did_you_mean(all.near(key))
        .panic();
    }
  }
  if !table.contexts.is_empty() {
    check_contexts(table, &all);
  }
  all
}

const fn rests(table: &Table) -> usize {
  let (mut all, mut i) = (table.rest.len(), 0);
  while i < table.groups.len() {
    all += rests(table.groups[i].table);
    i += 1;
  }
  all
}

#[track_caller]
const fn check_contexts(table: &Table, all: &All) {
  let mut i = 0;
  while i < all.len {
    let name = &all.names[i];
    i += 1;
    check_context_list(table, name.name, name.only);
    check_context_list(table, name.name, name.no_alone);
    check_context_list(table, name.name, name.no_empty);
  }
}

#[track_caller]
const fn check_context_list(table: &Table, word: &'static str, list: &[&str]) {
  let mut j = 0;
  while j < list.len() {
    if second(list[j], table.contexts).is_none() {
      let text = Text::new()
        .tick(table.of)
        .push(" is not read in the context ");
      text
        .tick(list[j])
        .push(", which its word ")
        .tick(word)
        .push(" names")
        .panic();
    }
    j += 1;
  }
}

impl Group {
  /// Whether the user has to write a word of the group, if `required` says it of the group alone.
  pub const fn requires(&self, required: bool) -> bool {
    if !required || self.fix.is_empty() {
      return required;
    }
    // One fixed word is the one that an enum asks for.
    if self.table.choice {
      return false;
    }
    let all = collect(self.table);
    let mut i = 0;
    while i < all.len {
      let name = &all.names[i];
      if name.required && !name.optional && second(name.name, self.fix).is_none() {
        return true;
      }
      i += 1;
    }
    false
  }
}

impl Table {
  /// The same table. It stops the compilation when a word is there twice in one context, when a
  /// list or a rule names a word that is not there, or when a layer takes away what a rule or a
  /// group needs.
  #[track_caller]
  pub const fn checked(self) -> Self {
    let _ = collect(&self);
    self
  }
}
