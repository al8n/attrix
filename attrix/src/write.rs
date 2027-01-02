//! The way back: a value as the words that are read as it.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::{
  Ident, LitStr,
  ext::IdentExt,
  parse::{ParseStream, Parser},
};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  group::table_of,
  near,
  read::{Rest, Value, Words},
  reader,
  table::{Entry, Forms, Group, Link, Table},
};

/// What is written after a word.
#[derive(Clone, Debug)]
enum Tail {
  Alone,
  Eq(TokenStream),
  Paren(TokenStream),
}

/// A word that is written.
#[derive(Clone, Debug)]
struct Item {
  /// Empty for a name of the user's.
  name: &'static str,
  own: Option<OwnName>,
  tail: Tail,
  /// It equals the default, so it is written only if another word needs it.
  left_out: bool,
}

/// A name of the user's.
#[derive(Clone, Debug)]
struct OwnName {
  ident: Ident,
  /// Bare, it would be read as something else.
  quoted: bool,
}

impl Item {
  fn tokens(&self) -> TokenStream {
    let name = match &self.own {
      Some(OwnName {
        ident,
        quoted: true,
      }) => LitStr::new(&ident.unraw().to_string(), ident.span()).into_token_stream(),
      Some(own) => own.ident.to_token_stream(),
      None => self.name.parse().expect("a word is an identifier"),
    };
    match &self.tail {
      Tail::Alone => name,
      Tail::Eq(value) => quote!(#name = #value),
      Tail::Paren(all) => quote!(#name(#all)),
    }
  }

  fn is_off(&self) -> bool {
    matches!(&self.tail, Tail::Eq(value) if value.to_string() == "false")
  }

  fn text(&self) -> String {
    self.tokens().to_string()
  }
}

/// Collects the words of one level, in their order.
#[derive(Debug, Default)]
pub struct Writer {
  items: Vec<Item>,
  /// The only word that is asked for, as the user writes it.
  only: Option<&'static str>,
  /// The word that is written does not take `= ..`.
  pub(crate) no_eq: bool,
  /// It does not stand alone.
  pub(crate) no_alone: bool,
  /// Several of the word that is written would be read as one.
  pub(crate) joins: bool,
  /// What it holds may be the same twice.
  pub(crate) same: bool,
}

impl Writer {
  /// For one word.
  fn of_word(entry: &Entry, context: Option<&str>) -> Self {
    Self {
      no_eq: entry.no_eq,
      no_alone: entry.is_no_alone(context),
      joins: entry.joins,
      same: entry.same,
      ..Self::default()
    }
  }

  /// `name`
  pub fn alone(&mut self, name: &'static str) {
    self.push(name, Tail::Alone);
  }

  /// `name = value`
  pub fn eq(&mut self, name: &'static str, value: TokenStream) {
    self.push(name, Tail::Eq(value));
  }

  /// `name(all)`
  pub fn paren(&mut self, name: &'static str, all: TokenStream) {
    self.push(name, Tail::Paren(all));
  }

  fn push(&mut self, name: &'static str, tail: Tail) {
    self.items.push(Item {
      name,
      own: None,
      tail,
      left_out: false,
    });
  }

  fn extend(&mut self, name: &'static str, word: Self, left_out: bool) {
    let items = word.items.into_iter();
    self.items.extend(items.map(|item| Item {
      name,
      left_out,
      ..item
    }));
  }

  /// Whether a word is written. `on`: and not as `word = false`.
  fn has(&self, name: &str, on: bool) -> bool {
    let mut items = self.items.iter().filter(|item| !item.left_out);
    items.any(|item| item.name == name && !(on && item.is_off()))
  }

  /// The same for a word that is left out.
  fn leaves_out(&self, name: &str, on: bool) -> bool {
    let mut items = self.items.iter().filter(|item| item.left_out);
    items.any(|item| item.name == name && !(on && item.is_off()))
  }

  /// Writes a word all the same, each time that it is there.
  fn put_back(&mut self, name: &str) {
    for item in self.items.iter_mut().filter(|item| item.name == name) {
      item.left_out = false;
    }
  }

  /// How many words are written so far.
  fn count(&self) -> usize {
    self.items.iter().filter(|item| !item.left_out).count()
  }

  /// Leaves out what equals its default, but for what a word that is there needs.
  fn settle(self, table: &'static Table, cx: &Cx) -> Self {
    self.settle_in(table, &mut Vec::new(), cx)
  }

  /// The same for a table that is seen through `views`.
  fn settle_in(mut self, table: &'static Table, views: &mut Vec<&'static Group>, cx: &Cx) -> Self {
    while put_back(table, cx.context(), views, &mut self) {}
    self.items.retain(|item| !item.left_out);
    for own in self.items.iter_mut().filter_map(|item| item.own.as_mut()) {
      let found = near::entry_or_rest(table, &own.ident.unraw().to_string(), cx);
      own.quoted = !matches!(found, Ok((_, _, true)));
    }
    self
  }

  fn tokens(&self) -> TokenStream {
    let items = self.items.iter().map(Item::tokens);
    quote!(#(#items),*)
  }

  /// Whether the word is wanted.
  pub(crate) fn asks_for(&self, word: &str) -> bool {
    self.only.is_none_or(|only| only == word)
  }

  pub(crate) fn same(&self, other: &Self) -> bool {
    self.items.len() == other.items.len()
      && self
        .items
        .iter()
        .zip(&other.items)
        .all(|(a, b)| a.text() == b.text())
  }

  /// The words of the name `name`.
  fn of(&self, name: &str) -> Vec<String> {
    self
      .items
      .iter()
      .filter(|item| item.name == name)
      .map(Item::text)
      .collect()
  }
}

/// One step of it: what the rules of a table and of its groups ask for.
fn put_back(
  table: &'static Table,
  context: &'static str,
  views: &mut Vec<&'static Group>,
  out: &mut Writer,
) -> bool {
  let mut found = false;
  for rule in table.rules.iter().filter(|rule| rule.is_in(Some(context))) {
    let there = match seen(rule.word, views) {
      Seen::Word(word) => out.has(word, false),
      Seen::Fixed(_) => true,
      Seen::Hidden => false,
    };
    if !there || rule.link == Link::NotWith {
      continue;
    }
    let mut left_out = Vec::new();
    let mut has_one = false;
    for other in rule.others {
      let on = rule.on.contains(other);
      match seen(other, views) {
        Seen::Word(word) if out.has(word, on) => has_one = true,
        Seen::Word(word) if out.leaves_out(word, on) => left_out.push(word),
        Seen::Fixed(value) => has_one |= !(on && value == "false"),
        _ => {}
      }
    }
    if rule.link == Link::NeedsOne {
      left_out.truncate(usize::from(!has_one));
    }
    for word in left_out {
      out.put_back(word);
      found = true;
    }
  }
  for group in table.groups {
    views.push(group);
    found |= put_back(group.table, group.context.unwrap_or(context), views, out);
    views.pop();
  }
  found
}

/// How a word of the innermost group is seen from above.
enum Seen {
  /// The user writes it, by this name.
  Word(&'static str),
  /// A layer gives it this value.
  Fixed(&'static str),
  Hidden,
}

fn seen(own: &'static str, views: &[&'static Group]) -> Seen {
  let mut name = own;
  for group in views.iter().rev() {
    if let Some(value) = group.fixed(name) {
      return Seen::Fixed(value);
    }
    if !group.shows(name) {
      return Seen::Hidden;
    }
    name = group.outer(name);
  }
  Seen::Word(name)
}

/// Writes a group as the tokens that stand between the parentheses of `name(..)`, in the shortest
/// form.
///
/// A value that reading cannot give has a fault in `cx`, and the tokens are then not to be used:
///
/// ```
/// # fn f<G: attrix::Words>(group: &G) -> syn::Result<proc_macro2::TokenStream> {
/// let mut cx = attrix::Cx::default();
/// let tokens = attrix::write_group("view", group, &mut cx);
/// cx.finish(Some(tokens))
/// # }
/// ```
///
/// Such a value sets a word that a layer has hidden, or that this context does not have, or has
/// another value for a word that a layer gives, or has nothing that could be written.
pub fn write_group<G: Words>(name: &str, group: &G, cx: &mut Cx) -> TokenStream {
  let root = cx.item(Span::call_site());
  cx.open(name, root);
  cx.top(G::TABLE.contexts);
  let mut out = Writer::default();
  group.words_write(&mut out, cx);
  cx.close();
  out.settle(table_of::<G>(), cx).tokens()
}

/// Writes one word of a group. What equals the default is left out.
pub fn word<V: Value>(
  entry: &'static Entry,
  value: &V,
  default: Option<&V>,
  out: &mut Writer,
  cx: &mut Cx,
) {
  if !out.asks_for(&cx.spell(entry.name)) {
    return;
  }
  let context = Some(cx.context());
  let mut written = Writer::of_word(entry, context);
  let before = cx.faults().len();
  value.value_write(entry.name, &mut written, cx);
  let has_fault = cx.faults().len() > before;
  let is_refused = |item: &Item| match &item.tail {
    Tail::Alone => entry.is_no_alone(context),
    Tail::Eq(_) => entry.no_eq,
    Tail::Paren(all) => entry.is_no_empty(context) && all.is_empty(),
  };
  if written.items.iter().any(is_refused) {
    return unwritten(cx.spell(entry.name), cx);
  }
  let without = default.map(|default| {
    let mut without = Writer::of_word(entry, context);
    cx.unheard(|cx| default.value_write(entry.name, &mut without, cx));
    without
  });
  let left_out = without
    .as_ref()
    .is_some_and(|without| written.same(without));
  if written.items.is_empty() {
    if !has_fault && (entry.required || without.is_some() && !left_out) {
      unwritten(cx.spell(entry.name), cx);
    }
    return;
  }
  if left_out {
    let is_here = entry.off().is_none() && entry.is_in(Some(cx.context()));
    let name = cx.unheard(|cx| visible(entry.name, cx));
    if let Some(name) = name.filter(|_| is_here) {
      out.extend(name, written, true);
    }
    return;
  }
  let Some(name) = visible(entry.name, cx) else {
    return;
  };
  let kind = if let Some(feature) = entry.off() {
    let (feature, of) = (feature.name.to_owned(), feature.of.to_owned());
    Kind::Feature {
      word: name.to_owned(),
      feature,
      of,
    }
  } else if !entry.is_in(Some(cx.context())) {
    Kind::Elsewhere {
      word: name.to_owned(),
      at: cx.contexts_of(entry),
    }
  } else {
    return out.extend(name, written, false);
  };
  fault(kind, cx);
}

fn one<V: Value>(name: &'static str, value: &V, cx: &mut Cx) -> Writer {
  let mut out = Writer::default();
  value.value_write(name, &mut out, cx);
  out
}

/// Whether nothing is written for a value, and no fault says why.
pub(crate) fn is_silent<V: Value>(name: &'static str, value: &V, cx: &mut Cx) -> bool {
  let before = cx.faults().len();
  cx.unheard(|cx| one(name, value, cx).items.is_empty() && cx.faults().len() == before)
}

pub(crate) fn fault(kind: Kind, cx: &mut Cx) {
  let here = cx.here();
  cx.fault(&here, Part::Word, kind);
}

pub(crate) fn unwritten(word: String, cx: &mut Cx) {
  fault(Kind::Unwritten { word }, cx);
}

/// What the user writes for a word of the group that is written. `None` if the user does not write
/// it, and a fault if it is hidden.
fn visible(own: &'static str, cx: &mut Cx) -> Option<&'static str> {
  let mut name = own;
  for group in cx.views().iter().rev() {
    if group.hide.contains(&name) {
      fault(
        Kind::Hidden {
          word: name.to_owned(),
        },
        cx,
      );
      return None;
    }
    if group.fixed(name).is_some() {
      return None;
    }
    name = group.outer(name);
  }
  Some(name)
}

/// Writes a value under a name of the user's.
pub(crate) fn name<V: Value>(ident: &Ident, value: &V, out: &mut Writer, cx: &mut Cx) {
  let word = ident.unraw().to_string();
  let mut written = Writer::default();
  let fault = cx.caught(|cx| value.value_write("", &mut written, cx));
  if fault.is_some() || written.items.is_empty() {
    return unwritten(word, cx);
  }
  for item in written.items {
    let mut others = out.items.iter().filter_map(|item| item.own.as_ref());
    if !out.same && others.any(|other| other.ident.unraw() == word) {
      return fault_twice(word, cx);
    }
    let own = Some(OwnName {
      ident: ident.clone(),
      quoted: false,
    });
    out.items.push(Item { own, ..item });
  }
}

fn fault_twice(word: String, cx: &mut Cx) {
  fault(Kind::Twice { word }, cx);
}

/// Writes `name(..)` for names of the user's.
pub(crate) fn named(
  name: &'static str,
  table: &'static Table,
  out: &mut Writer,
  cx: &mut Cx,
  write: impl FnOnce(&mut Writer, &mut Cx),
) {
  let mut inner = Writer {
    same: out.same,
    ..Writer::default()
  };
  write(&mut inner, cx);
  if !inner.items.is_empty() {
    out.paren(name, inner.settle(table, cx).tokens());
  }
}

/// Writes the words of the field that takes those which no table knows.
pub fn rest<R: Rest>(
  entry: &'static Entry,
  value: &R,
  default: Option<&R>,
  out: &mut Writer,
  cx: &mut Cx,
) {
  if out.only.is_some() {
    return;
  }
  let all = |value: &R, cx: &mut Cx| {
    let mut names = Writer::of_word(entry, Some(cx.context()));
    value.rest_write(&mut names, cx);
    names
  };
  let names = all(value, cx);
  if let Some(default) = default {
    let is_it = cx.caught_in(|cx| all(default, cx).same(&names));
    if is_it {
      return;
    }
    if names.items.is_empty() {
      return unwritten(entry.name.to_owned(), cx);
    }
  }
  out.items.extend(names.items);
}

/// Writes a group whose words stand beside the others.
pub fn group<G: Words>(group: &'static Group, value: &G, out: &mut Writer, cx: &mut Cx) {
  let (before, first) = (cx.faults().len(), out.items.len());
  cx.through(group, |cx| value.words_write(out, cx));
  if out.only.is_none() && !group.fix.is_empty() && cx.faults().len() == before {
    let items = out.items[first..].to_vec();
    cx.within(group, |cx| check_fixed(group, value, items, cx));
  }
}

/// A fixed word is not written, so what is read back has the value of the layer. Reads `items`, which
/// are written for the value, and refuses the value if that gives another one.
fn check_fixed<G: Words>(group: &'static Group, value: &G, items: Vec<Item>, cx: &mut Cx) {
  let all = level(value, cx);
  let mut views = cx.views();
  views.push(group);
  let own = |name: &'static str, views: &[&'static Group]| {
    let mut views = views.iter();
    views.try_fold(name, |name, view| view.inner(name))
  };
  let seen = Writer {
    items,
    ..Writer::default()
  };
  let mut seen = seen.settle_in(group.table, &mut views, cx);
  for item in &mut seen.items {
    item.name = own(item.name, &views).unwrap_or(item.name);
  }
  let seen = seen.tokens();
  let mut again = None;
  let read = |cx: &mut Cx| {
    let here = cx.here();
    cx.open("", here);
    let mut draft = G::Draft::default();
    let parser = |input: ParseStream<'_>| {
      reader::words(table_of::<G>(), input, cx, &mut |word, cx| {
        G::words_read(&mut draft, word, cx)
      });
      Ok(())
    };
    // What is left over is refused in the loop.
    let _ = parser.parse2(seen);
    // The layers above may give words of this group too.
    for (i, view) in views[..views.len() - 1].iter().enumerate() {
      for (name, value) in view.fix {
        if let Some(name) = own(name, &views[i + 1..]) {
          crate::group::fix::<G>(group, &mut draft, name, value, cx);
        }
      }
    }
    again = crate::group::finish_group(group, draft, cx).map(|value: G| level(&value, cx));
    cx.close();
  };
  let fault_of_it = cx.caught(|cx| cx.apart(read));
  let again = again.filter(|_| fault_of_it.is_none());
  if again.as_ref().is_some_and(|again| again.same(&all)) {
    return;
  }
  let differs = |(name, _): &&(&'static str, _)| {
    again
      .as_ref()
      .is_none_or(|again| again.of(name) != all.of(name))
  };
  if let Some((name, value)) = group.fix.iter().find(differs) {
    let (word, value) = ((*name).to_owned(), (*value).to_owned());
    fault(Kind::Fixed { word, value }, cx);
  }
}

/// The words of a group by its own names.
fn level<G: Words>(value: &G, cx: &mut Cx) -> Writer {
  into(value, Writer::default(), cx)
}

fn into<G: Words>(value: &G, mut out: Writer, cx: &mut Cx) -> Writer {
  let here = cx.here();
  cx.open("", here);
  value.words_write(&mut out, cx);
  cx.close();
  out.settle(table_of::<G>(), cx)
}

/// Writes a group whose words stand beside the others, and which is `default` without them.
pub fn group_or<G: Words>(
  flat: &'static Group,
  value: &G,
  default: &G,
  out: &mut Writer,
  cx: &mut Cx,
) {
  if !flat.fix.is_empty() || out.only.is_some() {
    return group(flat, value, out, cx);
  }
  let is_it = cx.caught_in(|cx| cx.through(flat, |cx| level(value, cx).same(&level(default, cx))));
  if !is_it {
    some(flat.table.of.to_owned(), out, cx, |out, cx| {
      group(flat, value, out, cx)
    });
  }
}

/// Writes a group that is the value of a word.
pub fn nested<G: Words + Value>(name: &'static str, value: &G, out: &mut Writer, cx: &mut Cx) {
  let inner = inner(name, value, cx);
  shortest::<G>(name, &inner, true, true, out);
}

/// The words in the parentheses of `name(..)`.
pub(crate) fn inner<G: Words>(name: &'static str, value: &G, cx: &mut Cx) -> Writer {
  let (word, here) = (cx.spell(name), cx.here());
  cx.open(&word, here);
  let mut inner = Writer::default();
  let table = table_of::<G>();
  cx.inside(table, |cx| value.words_write(&mut inner, cx));
  cx.close();
  inner.settle(table, cx)
}

/// Writes them in the shortest form. `alone` and `eq`: whether these forms say what the words say.
pub(crate) fn shortest<G: Words + Value>(
  name: &'static str,
  inner: &Writer,
  alone: bool,
  eq: bool,
  out: &mut Writer,
) {
  let takes_eq = eq && G::FORMS.has(Forms::EQ) && !out.no_eq;
  match &inner.items[..] {
    [] if alone && G::FORMS.has(Forms::ALONE) && !out.no_alone => out.alone(name),
    [
      Item {
        name: main,
        tail: Tail::Eq(value),
        ..
      },
    ] if G::MAIN == Some(*main) && takes_eq => {
      out.eq(name, value.clone());
    }
    [
      item @ Item {
        tail: Tail::Alone, ..
      },
    ] if G::TABLE.choice && takes_eq => out.eq(name, item.tokens()),
    _ => out.paren(name, inner.tokens()),
  }
}

/// Writes what is there, of what may be left out. Without any word it would be read as not there,
/// so then one stays that equals its default.
pub(crate) fn some(
  word: String,
  out: &mut Writer,
  cx: &mut Cx,
  write: impl FnOnce(&mut Writer, &mut Cx),
) {
  let (before, first) = ((out.count(), cx.faults().len()), out.items.len());
  write(out, cx);
  if before != (out.count(), cx.faults().len()) {
    return;
  }
  match out.items.get(first).map(|item| item.name) {
    Some(name) => out.put_back(name),
    None => unwritten(word, cx),
  }
}

/// Writes the value of a kind. Without tokens there is none.
pub fn value(name: &'static str, tokens: TokenStream, out: &mut Writer, cx: &mut Cx) {
  if tokens.is_empty() {
    unwritten(cx.spell(name), cx);
  } else {
    out.eq(name, tokens);
  }
}

/// Writes the entries of a list, each of which has to fit behind a `=`.
/// `sorted`: in the order of what is written, for values that have none.
pub(crate) fn list<'v, V: Value + 'v>(
  name: &'static str,
  values: impl IntoIterator<Item = &'v V>,
  sorted: bool,
  out: &mut Writer,
  cx: &mut Cx,
) {
  let mut all: Vec<TokenStream> = Vec::new();
  for value in values {
    let before = cx.faults().len();
    let Some(tokens) = entry(name, value, cx) else {
      if cx.faults().len() == before {
        unwritten(cx.spell(name), cx);
      }
      continue;
    };
    let text = tokens.to_string();
    if !out.same && all.iter().any(|old| old.to_string() == text) {
      fault(Kind::Twice { word: text }, cx);
    }
    all.push(tokens);
  }
  if sorted {
    all.sort_by_cached_key(ToString::to_string);
  }
  match &mut all[..] {
    [] => {}
    [one] if !out.no_eq => out.eq(name, std::mem::take(one)),
    _ => out.paren(name, quote!(#(#all),*)),
  }
}

/// A value as it stands behind a `=`, if that is how it is written.
pub(crate) fn entry<V: Value>(name: &'static str, value: &V, cx: &mut Cx) -> Option<TokenStream> {
  match &mut one(name, value, cx).items[..] {
    [
      Item {
        tail: Tail::Eq(tokens),
        ..
      },
    ] => Some(std::mem::take(tokens)),
    _ => None,
  }
}

/// The word `key` of a group as it is written. `None` if it is not.
pub(crate) fn key<G: Words>(value: &G, cx: &mut Cx) -> Option<String> {
  let key = G::TABLE.key?;
  let only = Writer {
    only: Some(key),
    ..Writer::default()
  };
  let words = cx.unheard(|cx| into(value, only, cx)).of(key);
  words.into_iter().next()
}
