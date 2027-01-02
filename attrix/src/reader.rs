//! The loop over the entries of a level, and where it goes on after a fault.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use syn::{
  Ident, LitBool, LitStr, Token,
  buffer::Cursor,
  ext::IdentExt,
  parse::{ParseBuffer, ParseStream, Parser, discouraged::Speculative},
  token,
};

use crate::{
  cx::{Cx, MAX_DEPTH},
  fault::{Kind, Part},
  near,
  place::{Place, State},
  read::{Form, Word},
  table::{Forms, Table},
};

/// What takes a word that was found. Not generic, so that the loop is compiled once.
pub(crate) type Take<'t> = &'t mut dyn FnMut(Word<'_>, &mut Cx);

/// Reads the words of one level.
pub(crate) fn words(table: &'static Table, input: ParseStream<'_>, cx: &mut Cx, take: Take<'_>) {
  cx.takes(table);
  entries(input, cx, &mut |input, place, cx| {
    entry(table, input, place, cx, take)
  });
}

/// Reads the values of a list, each as if it stood behind the `=` of `word`.
pub(crate) fn values(word: &str, input: ParseStream<'_>, cx: &mut Cx, take: Take<'_>) {
  entries(input, cx, &mut |input, place, cx| {
    cx.enter(place, word, input.span(), input.span());
    let state = State::At(place.clone());
    take(
      Word {
        name: "",
        ident: None,
        written: word,
        state,
        form: Form::Eq(input),
        joins: false,
        same: false,
      },
      cx,
    );
  });
}

pub(crate) type One<'t> = &'t mut dyn FnMut(ParseStream<'_>, &Place, &mut Cx);

/// Reads what stands between the commas of one level.
pub(crate) fn entries(input: ParseStream<'_>, cx: &mut Cx, one: One<'_>) {
  while !input.is_empty() {
    let place = cx.next();
    let start = input.fork();
    let before = cx.faults().len();
    if input.peek(Token![,]) {
      cx.enter(&place, "", input.span(), input.span());
      cx.fault(&place, Part::Word, Kind::Empty);
    } else {
      one(input, &place, cx);
      to_its_end(input, &place, cx);
    }
    if cx.faults().len() > before {
      go_on(input, &start);
    }
    // There is one, or this is the end.
    let _ = input.parse::<Option<Token![,]>>();
  }
}

/// Refuses what a reading has left before the next comma. No kind has to look for it.
pub(crate) fn to_its_end(input: ParseStream<'_>, place: &Place, cx: &mut Cx) {
  if !ends(input.cursor()) {
    cx.fault_near(place, Part::Value, Kind::Comma, Some(input.span()));
  }
}

fn ends(at: Cursor<'_>) -> bool {
  at.eof() || at.punct().is_some_and(|(punct, _)| punct.as_char() == ',')
}

fn entry(table: &Table, input: ParseStream<'_>, place: &Place, cx: &mut Cx, take: Take<'_>) {
  let at = input.span();
  // A name of the user's that is a word of the macro, or nearly one, stands in quotes.
  let quoted = table.rest().filter(|_| input.peek(LitStr));
  let ident = match quoted {
    Some(_) => input
      .parse()
      .and_then(|lit: LitStr| lit.parse_with(Ident::parse_any)),
    None => input.call(Ident::parse_any),
  };
  let Ok(ident) = ident else {
    cx.enter(place, "", at, at);
    return cx.fault(place, Part::Word, Kind::NotAWord);
  };
  let written = ident.unraw().to_string();
  cx.enter(place, &written, ident.span(), ident.span());
  let found = match quoted {
    Some((_, rest)) => Ok((rest, Some(cx.context()), true)),
    None => near::entry_or_rest(table, &written, cx),
  };
  let (entry, entry_context, is_own) = match found {
    Ok(found) => found,
    Err(kind) => return cx.fault(place, Part::Word, kind),
  };
  let (is_eq, is_paren) = (input.peek(Token![=]), input.peek(token::Paren));
  let form = match (is_eq, is_paren) {
    (true, _) => Forms::EQ,
    (_, true) => Forms::PAREN,
    _ => Forms::ALONE,
  };
  let takes = entry.takes(entry_context);
  if !takes.has(form) {
    return cx.fault(
      place,
      Part::Word,
      Kind::form_of(&written, entry, entry_context),
    );
  }
  let word = |form| {
    let state = State::At(place.clone());
    Word {
      name: &written,
      ident: is_own.then_some(&ident),
      written: &written,
      state,
      form,
      joins: false,
      same: false,
    }
  };
  if is_eq {
    let _ = input.parse::<Token![=]>();
    if ends(input.cursor()) {
      return cx.fault(place, Part::Word, Kind::NoValue { word: written });
    }
    cx.value_at(place, input.span(), says_false(input));
    take(word(Form::Eq(input)), cx);
  } else if !is_paren {
    take(word(Form::Alone), cx);
  } else if cx.depth() == MAX_DEPTH {
    cx.fault(place, Part::Word, Kind::TooDeep);
  } else if let Ok((span, content)) = parenthesized(input) {
    cx.value_at(place, span, false);
    if entry.is_no_empty(entry_context) && content.is_empty() {
      return cx.fault(place, Part::Value, Kind::nothing_in(&written));
    }
    cx.open(&written, place.clone());
    take(word(Form::Paren(&content)), cx);
    if !content.is_empty() {
      let kind = Kind::Value {
        text: "nothing more was expected here".to_owned(),
      };
      cx.fault_near(place, Part::Value, kind, Some(content.span()));
    }
    cx.close();
  }
}

fn says_false(input: ParseStream<'_>) -> bool {
  let ahead = input.fork();
  ahead.parse::<LitBool>().is_ok_and(|lit| !lit.value) && ends(ahead.cursor())
}

pub(crate) fn parenthesized<'a>(
  input: ParseStream<'a>,
) -> syn::Result<(proc_macro2::Span, ParseBuffer<'a>)> {
  let content;
  let paren = syn::parenthesized!(content in input);
  Ok((paren.span.join(), content))
}

/// A value: everything up to the next comma.
pub(crate) fn to_comma(input: ParseStream<'_>) -> TokenStream {
  let end = value_end(input.cursor());
  let mut all = TokenStream::new();
  while input.cursor() != end {
    let Ok(token) = input.parse::<TokenTree>() else {
      break;
    };
    all.extend([token]);
  }
  all
}

/// Goes to the comma behind an entry that has a fault.
fn go_on(input: ParseStream<'_>, start: ParseStream<'_>) {
  // A value that was read, and then refused, has found its comma. One that stopped on its way may
  // stand before a comma that belongs to it, as the first one of `Map<A, B` does.
  let found = behind(start.cursor());
  if !ends(input.cursor()) || found > input.cursor() {
    let _ = start.step(|from| Ok(((), behind(*from))));
    input.advance_to(start);
  }
}

/// The entry that begins with `word`, as it is written.
pub(crate) fn written(input: ParseStream<'_>, word: &str) -> Option<String> {
  let mut at = input.cursor();
  loop {
    let end = behind(at);
    if at
      .ident()
      .is_some_and(|(there, next)| there.unraw() == word && is_word_tail(next))
    {
      let mut all = TokenStream::new();
      while at != end {
        let (token, next) = at.token_tree()?;
        all.extend([token]);
        at = next;
      }
      return Some(all.to_string());
    }
    (_, at) = end.punct()?;
  }
}

/// What may stand directly behind a word name: `=`, `(`, `,`, or end of input.
fn is_word_tail(at: Cursor<'_>) -> bool {
  ends(at)
    || at.punct().is_some_and(|(punct, _)| punct.as_char() == '=')
    || at.group(Delimiter::Parenthesis).is_some()
}

/// The next comma that is neither between `<` and `>` nor among the arguments of a closure.
fn behind(at: Cursor<'_>) -> Cursor<'_> {
  comma(at, ' ')
}

/// The same from behind a `=`.
fn value_end(at: Cursor<'_>) -> Cursor<'_> {
  comma(at, '=')
}

/// `last`: what stands before `at`.
fn comma(mut at: Cursor<'_>, mut last: char) -> Cursor<'_> {
  while !ends(at) {
    let Some((token, next)) = at.token_tree() else {
      break;
    };
    at = next;
    last = match token {
      TokenTree::Punct(punct) => {
        let close = match punct.as_char() {
          '<' => Some(after_angle(at)),
          '|' if last == '=' || last == '|' => Some(after_bar(at)),
          _ => None,
        };
        // Without its other half it is an operator.
        at = close.flatten().unwrap_or(at);
        punct.as_char()
      }
      // `= move |a, b| ..`, `|a| move |b, c| ..`
      TokenTree::Ident(ident) if ident == "move" => last,
      _ => ' ',
    };
  }
  at
}

/// Behind the `>` that belongs to the `<` before `at`.
fn after_angle(mut at: Cursor<'_>) -> Option<Cursor<'_>> {
  let (mut open, mut last) = (1usize, ' ');
  while open > 0 {
    let (token, next) = at.token_tree()?;
    at = next;
    let TokenTree::Punct(punct) = token else {
      last = ' ';
      continue;
    };
    match punct.as_char() {
      '<' => open += 1,
      '>' if last != '-' && last != '=' => open -= 1,
      _ => {}
    }
    last = punct.as_char();
  }
  Some(at)
}

fn after_bar(mut at: Cursor<'_>) -> Option<Cursor<'_>> {
  loop {
    let (token, next) = at.token_tree()?;
    at = next;
    if matches!(token, TokenTree::Punct(punct) if punct.as_char() == '|') {
      return Some(at);
    }
  }
}

/// Reads a value. If all of it is one group without delimiters, `read` gets what is in the group.
pub(crate) fn undelimited<T>(
  input: ParseStream<'_>,
  read: impl FnOnce(ParseStream<'_>) -> syn::Result<T>,
) -> syn::Result<T> {
  let whole = |at: Cursor<'_>| match at.token_tree() {
    Some((TokenTree::Group(group), next)) if group.delimiter() == Delimiter::None && ends(next) => {
      Some(group)
    }
    _ => None,
  };
  let Some(mut group) = whole(input.cursor()) else {
    return read(input);
  };
  input.parse::<TokenTree>()?;
  while let Some(inner) = alone(&group) {
    group = inner;
  }
  // In parentheses, so that an error at the end of it has a span.
  let mut parens = Group::new(Delimiter::Parenthesis, group.stream());
  parens.set_span(group.span());
  let parser = |input: ParseStream<'_>| {
    let (_, content) = parenthesized(input)?;
    let value = read(&content)?;
    if content.is_empty() {
      Ok(value)
    } else {
      Err(content.error("expected `,`"))
    }
  };
  parser.parse2(TokenTree::Group(parens).into())
}

/// The group without delimiters that is all there is in another one.
fn alone(group: &Group) -> Option<Group> {
  let mut tokens = group.stream().into_iter();
  match (tokens.next(), tokens.next()) {
    (Some(TokenTree::Group(inner)), None) if inner.delimiter() == Delimiter::None => Some(inner),
    _ => None,
  }
}
