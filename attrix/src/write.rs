//! The way back: a value as the words that are read as it.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{ParseStream, Parser};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  read::{Value, Words},
  reader,
  table::{Entry, Forms, Group},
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
  name: &'static str,
  tail: Tail,
}

impl Item {
  fn tokens(&self) -> TokenStream {
    let name: TokenStream = self.name.parse().expect("a word is an identifier");
    match &self.tail {
      Tail::Alone => name,
      Tail::Eq(value) => quote!(#name = #value),
      Tail::Paren(all) => quote!(#name(#all)),
    }
  }

  fn text(&self) -> String {
    self.tokens().to_string()
  }
}

/// Collects the words of one level, in their order.
#[derive(Debug, Default)]
pub struct Writer {
  items: Vec<Item>,
}

impl Writer {
  /// `name`
  pub fn alone(&mut self, name: &'static str) {
    self.items.push(Item {
      name,
      tail: Tail::Alone,
    });
  }

  /// `name = value`
  pub fn eq(&mut self, name: &'static str, value: TokenStream) {
    self.items.push(Item {
      name,
      tail: Tail::Eq(value),
    });
  }

  /// `name(all)`
  pub fn paren(&mut self, name: &'static str, all: TokenStream) {
    self.items.push(Item {
      name,
      tail: Tail::Paren(all),
    });
  }

  fn tokens(&self) -> TokenStream {
    let items = self.items.iter().map(Item::tokens);
    quote!(#(#items),*)
  }

  fn same(&self, other: &Self) -> bool {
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
  out.tokens()
}

/// Writes one word of a group. What equals the default is left out.
pub fn word<V: Value>(
  entry: &'static Entry,
  value: &V,
  default: Option<&V>,
  out: &mut Writer,
  cx: &mut Cx,
) {
  let written = one(entry.name, value, cx);
  if let Some(default) = default {
    let without = cx.unheard(|cx| one(entry.name, default, cx));
    if written.same(&without) {
      return;
    }
    if written.items.is_empty() {
      return unwritten(cx.spell(entry.name), cx);
    }
  }
  if written.items.is_empty() {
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
    return out
      .items
      .extend(written.items.into_iter().map(|item| Item { name, ..item }));
  };
  fault(kind, cx);
}

fn one<V: Value>(name: &'static str, value: &V, cx: &mut Cx) -> Writer {
  let mut out = Writer::default();
  value.value_write(name, &mut out, cx);
  out
}

fn fault(kind: Kind, cx: &mut Cx) {
  let here = cx.here();
  cx.fault(&here, Part::Word, kind);
}

fn unwritten(word: String, cx: &mut Cx) {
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

/// Writes a group whose words stand beside the others.
pub fn group<G: Words>(group: &'static Group, value: &G, out: &mut Writer, cx: &mut Cx) {
  let before = cx.faults().len();
  cx.through(group, |cx| value.words_write(out, cx));
  if !group.fix.is_empty() && cx.faults().len() == before {
    check_fixed(group, value, cx);
  }
}

/// A fixed word is not written, so what is read back has the value of the layer. Reads the rest
/// back, and refuses the value if that gives another one.
fn check_fixed<G: Words>(group: &'static Group, value: &G, cx: &mut Cx) {
  let all = level(value, cx);
  let seen = all
    .items
    .iter()
    .filter(|item| group.fixed(item.name).is_none());
  let seen = Writer {
    items: seen.cloned().collect(),
  }
  .tokens();
  let mut again = None;
  let fault_of_it = cx.caught(|cx| {
    let here = cx.here();
    cx.open("", here);
    let mut draft = G::Draft::default();
    let parser = |input: ParseStream<'_>| {
      reader::words(&G::TABLE, input, cx, &mut |word, cx| {
        G::words_read(&mut draft, word, cx)
      });
      Ok(())
    };
    // What is left over is refused in the loop.
    let _ = parser.parse2(seen);
    again = crate::group::finish_group(group, draft, cx).map(|value: G| level(&value, cx));
    cx.close();
  });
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
  let here = cx.here();
  cx.open("", here);
  let mut out = Writer::default();
  value.words_write(&mut out, cx);
  cx.close();
  out
}

/// Writes a group that is the value of a word.
pub fn nested<G: Words + Value>(name: &'static str, value: &G, out: &mut Writer, cx: &mut Cx) {
  let (word, here) = (cx.spell(name), cx.here());
  cx.open(&word, here);
  let mut inner = Writer::default();
  value.words_write(&mut inner, cx);
  cx.close();
  match &inner.items[..] {
    [] if G::FORMS.has(Forms::ALONE) => out.alone(name),
    [
      Item {
        name: main,
        tail: Tail::Eq(value),
      },
    ] if G::FORMS.has(Forms::EQ) && G::MAIN == Some(*main) => {
      out.eq(name, value.clone());
    }
    _ => out.paren(name, inner.tokens()),
  }
}

/// Writes what is there, of what may be left out. Without any word it would be read as not there.
pub(crate) fn some(
  word: String,
  out: &mut Writer,
  cx: &mut Cx,
  write: impl FnOnce(&mut Writer, &mut Cx),
) {
  let before = (out.items.len(), cx.faults().len());
  write(out, cx);
  if before == (out.items.len(), cx.faults().len()) {
    unwritten(word, cx);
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
pub(crate) fn list<V: Value>(name: &'static str, values: &[V], out: &mut Writer, cx: &mut Cx) {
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
    if all.iter().any(|old| old.to_string() == text) {
      fault(Kind::Twice { word: text }, cx);
    }
    all.push(tokens);
  }
  match &mut all[..] {
    [] => {}
    [one] => out.eq(name, std::mem::take(one)),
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
pub(crate) fn key<G: Words>(key: Option<&str>, value: &G, cx: &mut Cx) -> Option<String> {
  let words = cx.unheard(|cx| level(value, cx)).of(key?);
  words.into_iter().next()
}
