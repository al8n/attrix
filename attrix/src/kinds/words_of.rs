//! Names of a table's words, as the value of a word.

use std::{fmt, marker::PhantomData};

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, ext::IdentExt, parse::ParseStream, token};

use crate::{
  cx::{Cx, MAX_DEPTH},
  draft::Seen,
  fault::{Kind, Part},
  group::table_of,
  kinds::bare_or_quoted,
  near,
  place::{Place, State},
  read::{Form, Value, Word, Words},
  reader,
  table::{Forms, Table},
  write::{self, Writer},
};

/// `skip(get, list(len, at))`: words of the group `G`, each alone, or with words of its parentheses.
///
/// One that `G` does not have is refused, with the nearest name or the place where it belongs. They
/// are the words of the context that is read. `skip = get` is `skip(get)`, and it may be repeated.
/// `skip` alone is all of them; `#[attrix(no_alone)]` on the field refuses that.
///
/// `G` may be the group that the word itself stands in. Where only some of a group's words can be
/// named, `G` is a struct that flattens the group and hides the others.
///
/// ```
/// use attrix::{Attrix, Flag, WordsOf, syn};
///
/// #[derive(Attrix, Clone)]
/// #[attrix(name = view)]
/// struct View {
///   get: Flag,
///   set: Flag,
///   skip: WordsOf<View>,
/// }
///
/// let attr: syn::Attribute = syn::parse_quote!(#[view(skip(get))]);
/// let view: View = attr.parse_args()?;
/// assert!(view.skip.has(&["get"]) && !view.skip.has(&["set"]));
///
/// let attr: syn::Attribute = syn::parse_quote!(#[view(skip(gett))]);
/// let error = attr.parse_args::<View>().err().unwrap();
/// assert!(error.to_string().ends_with("did you mean `get`?"));
/// # Ok::<(), syn::Error>(())
/// ```
pub struct WordsOf<G> {
  /// The word stands there alone.
  pub all: bool,
  /// Each word, behind those in whose parentheses it stands: `[list, len]`.
  pub words: Vec<Vec<Ident>>,
  group: PhantomData<fn() -> G>,
}

impl<G> WordsOf<G> {
  /// These words, each behind those in whose parentheses it stands.
  pub fn new(words: Vec<Vec<Ident>>) -> Self {
    Self {
      all: false,
      words,
      group: PhantomData,
    }
  }

  /// Whether a word is named, or one in whose parentheses it stands: `["list", "len"]` is in
  /// `skip(list(len))`, in `skip(list)` and in `skip`.
  pub fn has(&self, word: &[&str]) -> bool {
    let leads = |path: &Vec<Ident>| {
      let mut names = path.iter().zip(word);
      path.len() <= word.len() && names.all(|(name, word)| name.unraw() == *word)
    };
    self.all || self.words.iter().any(leads)
  }

  /// Whether no word is named.
  pub fn is_empty(&self) -> bool {
    !self.all && self.words.is_empty()
  }
}

impl<G> Default for WordsOf<G> {
  fn default() -> Self {
    Self::new(Vec::new())
  }
}

impl<G> Clone for WordsOf<G> {
  fn clone(&self) -> Self {
    Self {
      all: self.all,
      ..Self::new(self.words.clone())
    }
  }
}

impl<G> fmt::Debug for WordsOf<G> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut out = f.debug_struct("WordsOf");
    out.field("all", &self.all).field("words", &self.words);
    out.finish()
  }
}

impl<G> PartialEq for WordsOf<G> {
  fn eq(&self, other: &Self) -> bool {
    (self.all, &self.words) == (other.all, &other.words)
  }
}

impl<G> Eq for WordsOf<G> {}

/// The words that are read.
#[derive(Clone, Default)]
pub struct Paths {
  seen: Seen,
  all: bool,
  words: Vec<Vec<Ident>>,
  same: bool,
}

impl Paths {
  /// Reads the words of one level, which stand in the parentheses of `around`.
  fn level(
    &mut self,
    table: &'static Table,
    around: &[Ident],
    input: ParseStream<'_>,
    cx: &mut Cx,
  ) {
    cx.takes(table);
    cx.inside(table, |cx| {
      reader::entries(input, cx, &mut |input, place, cx| {
        self.one(table, around, input, place, cx)
      });
    });
  }

  fn one(
    &mut self,
    table: &'static Table,
    around: &[Ident],
    input: ParseStream<'_>,
    place: &Place,
    cx: &mut Cx,
  ) {
    let at = input.span();
    let Ok(ident) = bare_or_quoted(input, Ident::parse_any) else {
      cx.enter(place, "", at, at);
      return cx.fault(place, Part::Word, Kind::NotAWord);
    };
    let word = ident.unraw().to_string();
    cx.enter(place, &word, at, at);
    let (entry, _) = match near::entry(table, &word, cx) {
      Ok(entry) => entry,
      Err(kind) => return cx.fault(place, Part::Word, kind),
    };
    let path = [around, &[ident]].concat();
    if !input.peek(token::Paren) {
      if !self.same && has(&self.words, &path) {
        return cx.fault(place, Part::Word, Kind::Twice { word });
      }
      return self.words.push(path);
    }
    let Some(inside) = entry.inside else {
      return cx.fault(place, Part::Word, Kind::form(&word, Forms::ALONE));
    };
    if cx.depth() == MAX_DEPTH {
      return cx.fault(place, Part::Word, Kind::TooDeep);
    }
    let Ok((span, content)) = reader::parenthesized(input) else {
      return;
    };
    cx.value_at(place, span, false);
    if content.is_empty() {
      return cx.fault(place, Part::Value, Kind::nothing_in(&word));
    }
    cx.open(&word, place.clone());
    cx.below(table, &word, |cx| self.level(inside(), &path, &content, cx));
    cx.close();
  }
}

impl<G: Words> Value for WordsOf<G> {
  const FORMS: Forms = Forms::ALONE.or(Forms::EQ).or(Forms::PAREN);
  const REQUIRED: bool = false;
  const REPEATS: bool = true;
  type Draft = Paths;

  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    draft.seen.add(&word.state);
    draft.same = word.same;
    let table = table_of::<G>();
    match word.form {
      Form::Alone => draft.all = true,
      Form::Paren(input) if input.is_empty() => {
        let kind = Kind::nothing_in(word.written);
        cx.fault(&word.place(cx), Part::Value, kind);
      }
      Form::Paren(input) => draft.level(table, &[], input, cx),
      Form::Eq(input) => {
        cx.open(word.written, word.place(cx));
        cx.takes(table);
        let place = cx.next();
        draft.one(table, &[], input, &place, cx);
        cx.close();
      }
    }
  }

  fn value_nth(draft: &Self::Draft) -> u16 {
    draft.seen.nth()
  }

  fn value_state(draft: &Self::Draft) -> State {
    draft.seen.state()
  }

  fn value_also(draft: &Self::Draft) -> Vec<Place> {
    draft.seen.also()
  }

  fn value_finish(draft: Self::Draft, _: &'static str, _: &mut Cx) -> Option<Self> {
    Some(Self {
      all: draft.all,
      ..Self::new(draft.words)
    })
  }

  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
    for (i, path) in self.words.iter().enumerate() {
      if !is_there(table_of::<G>(), path, cx) {
        write::unwritten(cx.spell(name), cx);
      } else if !out.same && has(&self.words[..i], path) {
        let word = tokens(&[path]).to_string();
        write::fault(Kind::Twice { word }, cx);
      }
    }
    if self.all {
      out.alone(name);
    }
    let words: Vec<_> = self.words.iter().map(Vec::as_slice).collect();
    match &words[..] {
      [] => {}
      [_] if !out.no_eq => out.eq(name, tokens(&words)),
      _ => out.paren(name, tokens(&words)),
    }
  }
}

/// Whether the same words are there. `r#type` is `type`.
fn has(paths: &[Vec<Ident>], path: &[Ident]) -> bool {
  let is_it = |other: &Vec<Ident>| {
    let same = |(a, b): (&Ident, &Ident)| a.unraw() == b.unraw();
    other.len() == path.len() && other.iter().zip(path).all(same)
  };
  paths.iter().any(is_it)
}

/// Whether the words lead from one to the next.
fn is_there(table: &'static Table, path: &[Ident], cx: &mut Cx) -> bool {
  let Some((first, rest)) = path.split_first() else {
    return false;
  };
  let word = first.unraw().to_string();
  match near::entry(table, &word, cx) {
    Err(_) => false,
    Ok(_) if rest.is_empty() => true,
    Ok((entry, _)) => entry
      .inside
      .is_some_and(|inside| cx.below(table, &word, |cx| is_there(inside(), rest, cx))),
  }
}

/// Neighbours that stand in the parentheses of one word are written in one pair of them.
fn tokens(paths: &[&[Ident]]) -> TokenStream {
  let together = |a: &&[Ident], b: &&[Ident]| a.len() > 1 && b.len() > 1 && a[0] == b[0];
  let entries = paths.chunk_by(together).filter_map(|run| {
    let (first, rest) = run.first()?.split_first()?;
    if rest.is_empty() {
      return Some(quote!(#first));
    }
    let rest: Vec<_> = run.iter().map(|path| &path[1..]).collect();
    let rest = tokens(&rest);
    Some(quote!(#first(#rest)))
  });
  quote!(#(#entries),*)
}
