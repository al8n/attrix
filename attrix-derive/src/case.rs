//! How a name becomes the word of it.

use syn::{LitStr, ext::IdentExt, parse::ParseStream};

use crate::alike::nearest;

/// The cases that give an identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
  Lower,
  Upper,
  Snake,
  ScreamingSnake,
  Camel,
  Pascal,
}

const ALL: [(&str, Case); 6] = [
  ("lowercase", Case::Lower),
  ("UPPERCASE", Case::Upper),
  ("snake_case", Case::Snake),
  ("SCREAMING_SNAKE_CASE", Case::ScreamingSnake),
  ("camelCase", Case::Camel),
  ("PascalCase", Case::Pascal),
];

impl Case {
  pub fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
    let (text, span) = if input.peek(LitStr) {
      let lit: LitStr = input.parse()?;
      (lit.value(), lit.span())
    } else {
      let ident = input.call(syn::Ident::parse_any)?;
      (ident.to_string(), ident.span())
    };
    if let Some((_, case)) = ALL.iter().find(|(name, _)| *name == text) {
      return Ok(*case);
    }
    let names = ALL.iter().map(|(name, _)| *name);
    let text = match nearest(&text, names.clone()) {
      Some(near) => format!("there is no case `{text}`, did you mean `{near}`?"),
      None => {
        let names: Vec<_> = names.map(|name| format!("`{name}`")).collect();
        format!("there is no case `{text}`; there are {}", names.join(", "))
      }
    };
    Err(syn::Error::new(span, text))
  }

  /// Of a field, whose name is in snake case. As in serde, `lowercase` and `UPPERCASE` keep the `_`
  /// of a field.
  pub fn of_field(self, name: &str) -> String {
    match self {
      Self::Lower | Self::Snake => name.to_owned(),
      Self::Upper | Self::ScreamingSnake => name.to_uppercase(),
      Self::Camel | Self::Pascal => {
        let parts = name.split('_').filter(|part| !part.is_empty());
        let parts = parts.enumerate().map(|(i, part)| match (self, i) {
          (Self::Camel, 0) => part.to_owned(),
          _ => capital(part),
        });
        parts.collect()
      }
    }
  }

  /// Of a variant, whose name in snake case is `name`.
  pub fn of_variant(self, name: &str) -> String {
    match self {
      Self::Lower => name.replace('_', ""),
      Self::Upper => name.replace('_', "").to_uppercase(),
      case => case.of_field(name),
    }
  }
}

fn capital(part: &str) -> String {
  let mut letters = part.chars();
  let first = letters.next().into_iter().flat_map(char::to_uppercase);
  first.chain(letters).collect()
}
