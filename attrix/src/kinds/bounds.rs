//! Lists of syntax that the written code takes over: bounds and attributes.

use quote::{ToTokens, quote};
use syn::{
  AttrStyle, Attribute, LitStr, Meta, Token, WherePredicate,
  parse::{Parse, ParseStream},
  punctuated::Punctuated,
  spanned::Spanned,
  token,
};

use crate::{
  cx::Cx,
  kind,
  kinds::{List, bare_or_quoted},
  place::{Place, State},
  read::{Value, Word},
  table::Forms,
  write::{self, Writer},
};

/// `word = T: Copy`, `word = "T: Copy, U: Clone"` and `word(T: Copy, U: Clone)`: bounds as in a
/// `where` clause. It may be repeated, and collects them all.
#[derive(Clone, Default)]
pub struct Bounds(pub Vec<WherePredicate>);

/// `word(serde(skip), doc = "..")`: attributes to hand on, each without its `#[` and `]`. It may be
/// repeated, and collects them all.
#[derive(Clone, Default)]
pub struct Attrs(pub Vec<Attribute>);

by_tokens!(Bounds, |all| quote!(#(#all),*));
by_tokens!(Attrs, |all| quote!(#(#all)*));

/// What is read behind one `=`.
#[derive(Clone)]
pub struct Behind(Vec<WherePredicate>);

kind!(
  Behind,
  |input| {
    if !input.peek(LitStr) {
      return Ok(Behind(vec![input.parse()?]));
    }
    let all: Punctuated<_, Token![,]> = bare_or_quoted(input, |input| match input.is_empty() {
      true => {
        let text = "expected a bound such as `T: Copy`";
        Err(syn::Error::new(input.span(), text))
      }
      false => Punctuated::parse_terminated(input),
    })?;
    Ok(Behind(all.into_iter().collect()))
  },
  |Behind(all)| quote!(#(#all),*)
);

fn attribute(input: ParseStream<'_>) -> syn::Result<Attribute> {
  let meta = Meta::parse(input)?;
  let span = meta.span();
  Ok(Attribute {
    pound_token: Token![#](span),
    style: AttrStyle::Outer,
    bracket_token: token::Bracket(span),
    meta,
  })
}

kind!(Attribute, attribute, |attr| attr.meta.to_token_stream());

macro_rules! lists {
  ($($ty:ident: $read:ty, $forms:expr, $all:expr;)*) => {$(
    impl Value for $ty {
      const FORMS: Forms = $forms;
      const REQUIRED: bool = false;
      const REPEATS: bool = true;
      type Draft = <List<$read> as Value>::Draft;

      fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        List::<$read>::value_read(draft, Word { same: true, ..word }, cx);
      }

      fn value_nth(draft: &Self::Draft) -> u16 {
        List::<$read>::value_nth(draft)
      }

      fn value_state(draft: &Self::Draft) -> State {
        List::<$read>::value_state(draft)
      }

      fn value_also(draft: &Self::Draft) -> Vec<Place> {
        List::<$read>::value_also(draft)
      }

      fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
        let all: fn(Vec<$read>) -> Self = $all;
        List::<$read>::value_finish(draft, name, cx).map(|list| all(list.0))
      }

      fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
        out.same = true;
        out.no_eq |= !Self::FORMS.has(Forms::EQ);
        write::list(name, &self.0, false, out, cx);
      }
    }
  )*};
}

lists! {
  Bounds: Behind, Forms::EQ.or(Forms::PAREN), |all| Self(all.into_iter().flat_map(|some| some.0).collect());
  Attrs: Attribute, Forms::PAREN, Self;
}
