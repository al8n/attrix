//! The ways in: attributes, the arguments of an attribute macro, and tokens.

use proc_macro2::{Span, TokenStream};
use syn::{
  Attribute, MacroDelimiter, Meta,
  ext::IdentExt,
  parse::{ParseStream, Parser},
  spanned::Spanned,
};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  group::table_of,
  place::Place,
  read::{Grouped, Words},
  reader,
};

/// Reads all attributes of one item that have one of the `names`, as one.
///
/// `at` is the item's span, for a word that is missing where there is no attribute. An attribute
/// without parentheses says nothing.
pub fn read_attributes<G: Words>(
  names: &[&str],
  at: Span,
  attrs: &[Attribute],
  cx: &mut Cx,
) -> Option<G> {
  let root = cx.item(at);
  read_attributes_of(names, &root, attrs, cx)
}

/// The same for an item that has its place.
pub(crate) fn read_attributes_of<G: Words>(
  names: &[&str],
  root: &Place,
  attrs: &[Attribute],
  cx: &mut Cx,
) -> Option<G> {
  let ours = attrs.iter();
  let ours = ours.filter_map(|attr| Some((name_of(attr, names)?, attr)));
  let ours: Vec<_> = ours.collect();
  let first = ours.first().map(|(name, _)| *name);
  let first = first.or(names.first().copied());
  read_top::<G>(first.unwrap_or_default(), root, cx, |draft, cx| {
    for (name, attr) in &ours {
      cx.rename_level(name);
      match &attr.meta {
        Meta::Path(_) => {}
        Meta::List(list) if matches!(list.delimiter, MacroDelimiter::Paren(_)) => {
          let before = cx.faults().len();
          let parser = |input: ParseStream<'_>| {
            read_words::<G>(input, draft, cx);
            Ok(())
          };
          let read = list.parse_args_with(parser);
          left_over(read, before, root, cx);
        }
        meta => cx.fault_near(root, Part::Word, Kind::Attribute, Some(meta.span())),
      }
    }
  })
}

/// Which of the names an attribute has. `a::b` is a name too, and `::a` is another one than `a`.
fn name_of<'n>(attr: &Attribute, names: &[&'n str]) -> Option<&'n str> {
  let path = attr.path();
  let is_it = |name: &&&str| {
    let mut name = name.split("::");
    let mut there = path.segments.iter();
    there.all(|one| name.next().is_some_and(|name| one.ident.unraw() == name))
      && name.next().is_none()
  };
  names
    .iter()
    .find(is_it)
    .copied()
    .filter(|_| path.leading_colon.is_none())
}

/// Whether an attribute has one of the names. The reading, `carry` and `take_off` all ask this.
pub fn is_one_of(attr: &Attribute, names: &[&str]) -> bool {
  name_of(attr, names).is_some()
}

/// Reads tokens that stand between the parentheses of `name(..)`.
pub fn read_group<G: Words>(name: &str, at: Span, tokens: TokenStream, cx: &mut Cx) -> Option<G> {
  let root = cx.item(at);
  read_args_of(&[name], &root, tokens, cx)
}

/// The same for an item that has its place.
pub(crate) fn read_args_of<G: Words>(
  names: &[&str],
  root: &Place,
  tokens: TokenStream,
  cx: &mut Cx,
) -> Option<G> {
  let name = names.first().copied().unwrap_or_default();
  read_top::<G>(name, root, cx, |draft, cx| {
    let before = cx.faults().len();
    let parser = |input: ParseStream<'_>| {
      read_words::<G>(input, draft, cx);
      Ok(())
    };
    let read = parser.parse2(tokens);
    left_over(read, before, root, cx);
  })
}

fn read_words<G: Words>(input: ParseStream<'_>, draft: &mut G::Draft, cx: &mut Cx) {
  reader::words(table_of::<G>(), input, cx, &mut |word, cx| {
    G::words_read(draft, word, cx)
  });
}

/// Tokens that a kind left in parentheses it opened itself. Only `syn` has seen them. Behind a fault
/// of this reading, after the first `before`, they are what the fault has left.
fn left_over(read: syn::Result<()>, before: usize, root: &Place, cx: &mut Cx) {
  if let Err(error) = read {
    if cx.faults().len() == before {
      let kind = Kind::Value {
        text: error.to_string(),
      };
      cx.fault_near(root, Part::Value, kind, Some(error.span()));
    }
  }
}

fn read_top<G: Words>(
  name: &str,
  root: &Place,
  cx: &mut Cx,
  read: impl FnOnce(&mut G::Draft, &mut Cx),
) -> Option<G> {
  cx.open(name, root.clone());
  let value = if cx.top(G::TABLE.contexts) {
    let mut draft = G::Draft::default();
    read(&mut draft, cx);
    G::words_finish(draft, cx)
  } else {
    let text = format!(
      "`{}` is not read in the context `{}`",
      G::TABLE.of,
      cx.context()
    );
    cx.fault(root, Part::Word, Kind::Mistake { text });
    None
  };
  cx.close();
  value
}

/// Reads every value that `G`, and the groups flattened into it at any depth, give with `fix`.
///
/// Such a value is otherwise read in the crate of the macro's user. Call this in a test. A group
/// that stands in the parentheses of a word is not looked at; it has its own call.
///
/// # Errors
///
/// Every value that cannot be read, or not to its end.
pub fn check_fixes<G: Grouped>() -> syn::Result<()> {
  check_fixes_of::<G::Group>()
}

fn check_fixes_of<G: Words>() -> syn::Result<()> {
  let contexts = G::TABLE.contexts.iter().map(|(name, _)| *name);
  let contexts: Vec<_> = if contexts.len() == 0 {
    vec![""]
  } else {
    contexts.collect()
  };
  let mut all: Option<syn::Error> = None;
  for context in contexts {
    let mut cx = Cx::new(context);
    cx.checks_fixes = true;
    let root = cx.item(Span::call_site());
    read_top::<G>(G::TABLE.of, &root, &mut cx, |_, _| {});
    for fault in cx
      .faults()
      .iter()
      .filter(|fault| matches!(fault.kind(), Kind::Fix { .. }))
    {
      let error = syn::Error::new(Span::call_site(), fault);
      match &mut all {
        Some(all) => all.combine(error),
        None => all = Some(error),
      }
    }
  }
  all.map_or(Ok(()), Err)
}
