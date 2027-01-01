//! Kinds and groups written by hand, and what reads and writes a group from text.
#![allow(dead_code, unused_imports, unused_macros)]

pub use attrix::{__private as p, read_attributes, read_group};
use attrix::{Cx, Flag, Value, Words, syn};
pub use p::{Entry, Feature, Forms, Group, Link, Rule, Table};
use p::{Slot, Span, State, Word};
use syn::parse::{ParseStream, Parser};

macro_rules! plain {
  ($ty:ident($inner:ty), $forms:expr, $read:expr) => {
    #[derive(Clone, Debug)]
    pub struct $ty(pub $inner);

    impl Value for $ty {
      const FORMS: Forms = $forms;
      type Draft = Slot<Self>;

      fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        let read: fn(ParseStream<'_>) -> syn::Result<$inner> = $read;
        draft.read(word, cx, |word, cx| match word.form {
          p::Form::Alone => None,
          _ => word.parse(cx, read).map(Self),
        });
      }

      fn value_state(draft: &Self::Draft) -> State {
        draft.state()
      }

      fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
        draft.finish(name, cx)
      }

      fn value_write(&self, name: &'static str, out: &mut p::Writer, cx: &mut Cx) {
        let value = &self.0;
        p::write_value(name, quote::quote!(#value), out, cx);
      }
    }
  };
}

plain!(Number(u32), Forms::EQ, |input| input
  .parse::<syn::LitInt>()?
  .base10_parse());
plain!(Any(syn::Expr), Forms::EQ, |input| input.parse());
plain!(Ty(syn::Type), Forms::EQ, |input| input.parse());
plain!(Vis(syn::Visibility), Forms::EQ, |input| input.parse());
plain!(On(bool), Forms::EQ, |input| Ok(
  input.parse::<syn::LitBool>()?.value
));
// Leaves what stands behind its first name for somebody else to refuse.
plain!(First(syn::Ident), Forms::EQ.or(Forms::PAREN), |input| input
  .parse());
// The same, in parentheses that it opens itself.
plain!(Inner(syn::Ident), Forms::EQ, |input| {
  let content;
  syn::parenthesized!(content in input);
  content.parse()
});

/// Reads `text` as what stands in `#[x(..)]`, in a context.
pub fn read_in<G: Words>(context: &'static str, text: &str) -> Result<G, Vec<String>> {
  let mut cx = Cx::new(context);
  let tokens = text.parse().expect("tokens");
  let value = read_group::<G>("x", Span::call_site(), tokens, &mut cx);
  let faults: Vec<String> = cx.faults().iter().map(ToString::to_string).collect();
  match value {
    Some(value) if faults.is_empty() => Ok(value),
    _ => Err(faults),
  }
}

pub fn read<G: Words>(text: &str) -> Result<G, Vec<String>> {
  read_in("", text)
}

/// The faults alone.
pub fn faults<G: Words>(text: &str) -> Vec<String> {
  read::<G>(text).err().unwrap_or_default()
}

/// Each fault of an item with its attributes, with the source that it points at and its place.
pub fn marked<G: Words>(source: &str) -> Vec<(String, String, String)> {
  let attrs = syn::Attribute::parse_outer
    .parse_str(source)
    .expect("attributes");
  let mut cx = Cx::default();
  read_attributes::<G>(&["x", "old_x"], Span::call_site(), &attrs, &mut cx);
  let fault = |fault: &attrix::Fault| {
    let span = fault
      .near()
      .unwrap_or_else(|| cx.span(fault.place(), fault.part()));
    let at = span.source_text().unwrap_or_default();
    (fault.to_string(), at, fault.place().to_string())
  };
  cx.faults().iter().map(fault).collect()
}

/// Writes a group as what stands in `#[x(..)]`, in a context.
pub fn write_in<G: Words>(context: &'static str, group: &G) -> Result<String, Vec<String>> {
  let mut cx = Cx::new(context);
  let tokens = attrix::write_group("x", group, &mut cx);
  match cx.faults() {
    [] => Ok(tokens.to_string()),
    faults => Err(faults.iter().map(ToString::to_string).collect()),
  }
}

pub fn write<G: Words>(group: &G) -> Result<String, Vec<String>> {
  write_in("", group)
}

/// A group of the one word `v`.
#[derive(Clone, Debug)]
pub struct One<V>(pub V);

/// A group of the words `v` and `w`.
#[derive(Clone, Debug)]
pub struct Two<V>(pub V, pub Flag);

impl<V: Value> Words for One<V> {
  const RAW: Table = Table {
    of: "One",
    own: &[Entry::of::<V>("v")],
    ..Table::EMPTY
  };
  const TABLE: Table = Self::RAW.checked();
  const REQUIRED: bool = V::REQUIRED;
  type Draft = V::Draft;

  fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    V::value_read(draft, word, cx);
  }

  fn words_state(draft: &Self::Draft, _: Option<&str>) -> State {
    V::value_state(draft)
  }

  fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self> {
    V::value_finish(draft, "v", cx).map(Self)
  }

  fn words_write(&self, out: &mut p::Writer, cx: &mut Cx) {
    p::write_word(&Self::TABLE.own[0], &self.0, None, out, cx);
  }
}

impl<V: Value> Words for Two<V> {
  const RAW: Table = Table {
    of: "Two",
    own: &[Entry::of::<V>("v"), Entry::of::<Flag>("w")],
    ..Table::EMPTY
  };
  const TABLE: Table = Self::RAW.checked();
  const REQUIRED: bool = V::REQUIRED;
  type Draft = (V::Draft, <Flag as Value>::Draft);

  fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    match word.name {
      "v" => V::value_read(&mut draft.0, word, cx),
      _ => Flag::value_read(&mut draft.1, word, cx),
    }
  }

  fn words_state(draft: &Self::Draft, _: Option<&str>) -> State {
    V::value_state(&draft.0)
  }

  fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self> {
    let value = V::value_finish(draft.0, "v", cx);
    let flag = Flag::value_finish(draft.1, "w", cx);
    Some(Self(value?, flag?))
  }

  fn words_write(&self, out: &mut p::Writer, cx: &mut Cx) {
    p::write_word(&Self::TABLE.own[0], &self.0, None, out, cx);
    p::write_word(&Self::TABLE.own[1], &self.1, None, out, cx);
  }
}
