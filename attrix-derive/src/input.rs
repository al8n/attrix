//! The pieces of an `#[attrix(..)]`, by the same rules as the attributes that it describes.

use proc_macro2::{Ident, Span, TokenStream, TokenTree};
use syn::{
  Expr, ExprLit, Lit, LitStr, Token, Type,
  ext::IdentExt,
  parenthesized,
  parse::{Parse, ParseStream},
  token,
};

use crate::alike::nearest;

/// The name of a word or of a context, with or without quotes.
#[derive(Clone)]
pub struct Name {
  pub text: String,
  pub span: Span,
}

impl Name {
  pub fn of(ident: &Ident) -> Self {
    Self {
      text: ident.unraw().to_string(),
      span: ident.span(),
    }
  }
}

impl Parse for Name {
  fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
    bare_or_quoted(input, Ident::parse_any).map(|ident| Self::of(&ident))
  }
}

/// What a word says if the user does not write it.
pub enum Without {
  /// `Default::default()`
  Own,
  /// An expression.
  Value(TokenStream),
}

fn bare_or_quoted<T>(
  input: ParseStream<'_>,
  read: fn(ParseStream<'_>) -> syn::Result<T>,
) -> syn::Result<T> {
  if input.peek(LitStr) {
    input.parse::<LitStr>()?.parse_with(read)
  } else {
    read(input)
  }
}

/// Reads `word ..` after `word ..`, with commas between them.
pub fn entries(
  input: ParseStream<'_>,
  mut one: impl FnMut(&Name, ParseStream<'_>) -> syn::Result<()>,
) -> syn::Result<()> {
  while !input.is_empty() {
    let word = input.call(Ident::parse_any)?;
    one(&Name::of(&word), input)?;
    if !input.is_empty() {
      input.parse::<Token![,]>()?;
    }
  }
  Ok(())
}

/// Reads `= one` or `(one, one)` into `all`.
pub fn list<T>(
  input: ParseStream<'_>,
  all: &mut Vec<T>,
  one: fn(ParseStream<'_>) -> syn::Result<T>,
) -> syn::Result<()> {
  if input.peek(Token![=]) {
    all.push(value(input, one)?);
    return Ok(());
  }
  let content;
  parenthesized!(content in input);
  let entries = content.parse_terminated(one, Token![,])?;
  if entries.is_empty() {
    return Err(content.error("there is nothing in these parentheses"));
  }
  all.extend(entries);
  Ok(())
}

/// Reads `= one`.
pub fn value<T>(
  input: ParseStream<'_>,
  one: fn(ParseStream<'_>) -> syn::Result<T>,
) -> syn::Result<T> {
  input.parse::<Token![=]>()?;
  one(input)
}

/// Keeps a value, and refuses a second one.
pub fn once<T>(slot: &mut Option<T>, word: &Name, value: T) -> syn::Result<()> {
  if slot.is_some() {
    let text = format!("`{}` is given twice", word.text);
    return Err(syn::Error::new(word.span, text));
  }
  *slot = Some(value);
  Ok(())
}

/// `takes` lists the words that there are, each between two backticks.
pub fn unknown(word: &Name, takes: &str) -> syn::Error {
  let names = takes.split('`').skip(1).step_by(2);
  let text = match nearest(&word.text, names) {
    Some(near) => format!("unknown word `{}`, did you mean `{near}`?", word.text),
    None => format!("unknown word `{}`; it takes {takes}", word.text),
  };
  syn::Error::new(word.span, text)
}

pub fn text(input: ParseStream<'_>) -> syn::Result<String> {
  input.parse().map(|lit: LitStr| lit.value())
}

pub fn path(input: ParseStream<'_>) -> syn::Result<syn::Path> {
  bare_or_quoted(input, syn::Path::parse_mod_style)
}

/// A validated crate/module path for `runtime = ..`, returned as tokens.
pub fn runtime_path(input: ParseStream<'_>) -> syn::Result<String> {
  let path = path(input)?;
  let leading = path.leading_colon.is_some();
  let mut super_ok = !leading;
  for (index, segment) in path.segments.iter().enumerate() {
    let raw = segment.ident.to_string();
    match raw.as_str() {
      "crate" | "self" => {
        if leading || index > 0 {
          return Err(syn::Error::new(
            segment.ident.span(),
            format!("`{raw}` can stand only at the start of a path"),
          ));
        }
        super_ok = raw == "self";
      }
      "super" => {
        if !super_ok {
          return Err(syn::Error::new(
            segment.ident.span(),
            "`super` can stand only at the start of a path",
          ));
        }
      }
      _ => {
        if syn::parse_str::<Ident>(&raw).is_err() {
          return Err(syn::Error::new(
            segment.ident.span(),
            format!("expected a module name, found keyword `{raw}`"),
          ));
        }
        super_ok = false;
      }
    }
  }
  Ok(quote::ToTokens::to_token_stream(&path).to_string())
}

/// The path of an attribute: `doc`, `rustfmt::skip`.
pub fn attribute(input: ParseStream<'_>) -> syn::Result<Name> {
  let path = path(input)?;
  let names = path
    .segments
    .iter()
    .map(|one| one.ident.unraw().to_string());
  Ok(Name {
    text: names.collect::<Vec<_>>().join("::"),
    span: syn::spanned::Spanned::span(&path),
  })
}

/// `context` or `context = "text"`
pub fn context(input: ParseStream<'_>) -> syn::Result<(Name, String)> {
  let name: Name = input.parse()?;
  let text = match input.peek(Token![=]) {
    true => value(input, text)?,
    false => name.text.clone(),
  };
  Ok((name, text))
}

/// `Type = "text"`
pub fn other(input: ParseStream<'_>) -> syn::Result<(Type, String)> {
  Ok((input.parse()?, value(input, text)?))
}

/// `old` or `old = "now"`
pub fn earlier(input: ParseStream<'_>) -> syn::Result<(Name, Option<LitStr>)> {
  let old = input.parse()?;
  let now = match input.peek(Token![=]) {
    true => Some(value(input, |input| input.parse::<LitStr>())?),
    false => None,
  };
  Ok((old, now))
}

/// `own = new`
pub fn renamed(input: ParseStream<'_>) -> syn::Result<(Name, Name)> {
  Ok((input.parse()?, value(input, Name::parse)?))
}

/// How a word stands to others: `needs(a, b = true)`, `needs_one_of(a, b)` or `not_with(a, b)`, each
/// with `note = ".."` if the author says more of it.
pub struct Rule {
  /// The name of the link in the table.
  pub link: &'static str,
  /// Each with whether it has to be on.
  pub others: Vec<(Name, bool)>,
  pub note: String,
}

enum Part {
  Word((Name, bool)),
  Note(LitStr),
}

fn part(input: ParseStream<'_>) -> syn::Result<Part> {
  let is_note = input
    .fork()
    .parse::<Ident>()
    .is_ok_and(|word| word == "note");
  if is_note && input.peek2(Token![=]) && input.peek3(LitStr) {
    input.parse::<Ident>()?;
    return value(input, |input| input.parse::<LitStr>()).map(Part::Note);
  }
  needed(input).map(Part::Word)
}

pub fn rule(word: &Name, input: ParseStream<'_>) -> syn::Result<Rule> {
  let link = match word.text.as_str() {
    "needs" => "Needs",
    "needs_one_of" => "NeedsOne",
    _ => "NotWith",
  };
  let (mut parts, mut others, mut note) = (Vec::new(), Vec::new(), None);
  list(input, &mut parts, part)?;
  for part in parts {
    match part {
      Part::Word(word) => others.push(word),
      Part::Note(_) if note.is_some() => {
        return Err(syn::Error::new(word.span, "`note` is given twice"));
      }
      Part::Note(text) => note = Some(text.value()),
    }
  }
  if others.is_empty() {
    let text = format!("`{}` names no word", word.text);
    return Err(syn::Error::new(word.span, text));
  }
  if let ("NotWith", Some((name, _))) = (link, others.iter().find(|(_, on)| *on)) {
    let text = "`not_with` takes names alone";
    return Err(syn::Error::new(name.span, text));
  }
  let note = note.unwrap_or_default();
  Ok(Rule { link, others, note })
}

/// `word` or `word = true`, and whether it is the second
pub fn needed(input: ParseStream<'_>) -> syn::Result<(Name, bool)> {
  let name = input.parse()?;
  if !input.peek(Token![=]) {
    return Ok((name, false));
  }
  let lit: syn::LitBool = value(input, syn::LitBool::parse)?;
  if !lit.value {
    return Err(syn::Error::new(
      lit.span,
      "only `= true` can be asked for; for a word that must not be there, use `not_with`",
    ));
  }
  Ok((name, true))
}

/// `word` or `word = value`, with the value as text
pub fn fixed(input: ParseStream<'_>) -> syn::Result<(Name, String)> {
  let name = input.parse()?;
  if !input.peek(Token![=]) {
    return Ok((name, String::new()));
  }
  let value = value(input, |input| {
    let mut value = TokenStream::new();
    while !input.is_empty() && !input.peek(Token![,]) {
      value.extend([input.parse::<TokenTree>()?]);
    }
    match value.is_empty() {
      true => Err(input.error("expected a value")),
      false => Ok(value),
    }
  })?;
  Ok((name, value.to_string()))
}

pub fn default(input: ParseStream<'_>) -> syn::Result<Without> {
  if !input.peek(Token![=]) {
    return Ok(Without::Own);
  }
  let expr: Expr = value(input, Expr::parse)?;
  if let Expr::Lit(ExprLit {
    attrs,
    lit: Lit::Str(lit),
  }) = &expr
  {
    if attrs.is_empty() {
      let path: syn::ExprPath = lit.parse().map_err(|_| {
        let text = "a quoted value is a path; for text, write an expression such as \
                    `String::from(\"..\")`";
        syn::Error::new(lit.span(), text)
      })?;
      return Ok(Without::Value(quote::quote!(#path())));
    }
  }
  Ok(Without::Value(quote::quote!(#expr)))
}

/// `= value`, which has to be there.
pub fn given(input: ParseStream<'_>) -> syn::Result<Without> {
  match input.peek(Token![=]) {
    true => default(input),
    false => Err(input.error("expected `= value`")),
  }
}

/// A function: a path in quotes, or an expression.
pub fn function(input: ParseStream<'_>) -> syn::Result<TokenStream> {
  let expr: Expr = input.parse()?;
  match &expr {
    Expr::Lit(ExprLit {
      attrs,
      lit: Lit::Str(lit),
    }) if attrs.is_empty() => {
      let path = lit.parse::<syn::ExprPath>();
      let path = path.map_err(|_| syn::Error::new(lit.span(), "a quoted function is a path"))?;
      Ok(quote::quote!(#path))
    }
    _ => Ok(quote::quote!(#expr)),
  }
}

/// What a function is given, and what it gives back.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Through {
  /// The value of another type, and the field.
  Map,
  /// The same, or an error.
  TryMap,
  /// The tokens, and the field or an error.
  With,
}

/// `map(type = T, fn = f)`, `try_map(..)` or `with = f`.
pub struct Map {
  pub through: Through,
  /// The type that is read. None for `with`.
  pub from: Option<Type>,
  pub read: TokenStream,
  pub write: Option<TokenStream>,
}

pub fn map(word: &Name, input: ParseStream<'_>) -> syn::Result<Map> {
  let through = match word.text.as_str() {
    "map" => Through::Map,
    "try_map" => Through::TryMap,
    _ => Through::With,
  };
  if through == Through::With && input.peek(Token![=]) {
    return Ok(Map {
      through,
      from: None,
      read: value(input, function)?,
      write: None,
    });
  }
  let (mut from, mut read, mut write) = (None, None, None);
  let content;
  parenthesized!(content in input);
  entries(&content, |word, input| match word.text.as_str() {
    "type" if through != Through::With => once(&mut from, word, value(input, ty)?),
    "fn" => once(&mut read, word, value(input, function)?),
    "write" => once(&mut write, word, value(input, function)?),
    _ if through == Through::With => Err(unknown(word, "`fn`, `write`")),
    _ => Err(unknown(word, "`type`, `fn`, `write`")),
  })?;
  let missing = |what: &str| syn::Error::new(word.span, format!("`{}` needs `{what}`", word.text));
  if through != Through::With && from.is_none() {
    return Err(missing("type"));
  }
  Ok(Map {
    through,
    from,
    read: read.ok_or_else(|| missing("fn"))?,
    write,
  })
}

pub fn ty(input: ParseStream<'_>) -> syn::Result<Type> {
  bare_or_quoted(input, Type::parse)
}

/// Whether the parentheses of a word follow.
pub fn is_open(input: ParseStream<'_>) -> bool {
  input.peek(token::Paren)
}
