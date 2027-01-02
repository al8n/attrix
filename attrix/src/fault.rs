//! What is wrong with an attribute, as data, and the text of it.

use std::fmt;

use proc_macro2::Span;

use crate::{
  place::Place,
  table::{Entry, Forms},
};

/// The part of an entry that a fault is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
  /// The word.
  Word,
  /// What stands after the word.
  Value,
}

/// What is wrong. The names in it are those that the user writes.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
  /// No word has this name.
  Unknown {
    /// The name.
    word: String,
    /// The word that is most like it.
    near: Option<String>,
    /// The words that there are. Empty if `near` is there, or if they are many.
    list: Vec<String>,
  },
  /// The word belongs to another place.
  Elsewhere {
    /// The word.
    word: String,
    /// Where it belongs, in the words of the macro's author.
    at: String,
  },
  /// The word stands in the parentheses of another one.
  Inside {
    /// The word.
    word: String,
    /// The words that it can stand in.
    around: Vec<String>,
  },
  /// The word stands beside the one in whose parentheses it is written.
  Beside {
    /// The word.
    word: String,
    /// The word around it.
    around: String,
  },
  /// The word is a name of the user's, where such are taken, and nearly a word of the macro.
  Like {
    /// The name.
    word: String,
    /// The word that is most like it.
    near: String,
  },
  /// The name is one of an earlier version.
  Renamed {
    /// The earlier name.
    old: String,
    /// What is written now: the name, or a form of the word.
    new: String,
  },
  /// The word needs a feature that is off.
  Feature {
    /// The word.
    word: String,
    /// The feature.
    feature: String,
    /// The library that has the feature.
    of: String,
  },
  /// The same again.
  Twice {
    /// The word, or the entry of a list.
    word: String,
  },
  /// One of these words has to be written.
  Missing {
    /// The words.
    words: Vec<String>,
    /// The word that asks for it, if they may be left out without that one.
    because: Option<String>,
  },
  /// A word is written without another one that it needs.
  Needs {
    /// The word that is written.
    word: String,
    /// What it needs: one of these.
    others: Vec<String>,
  },
  /// A word is written beside another one that excludes it.
  NotWith {
    /// The later word.
    word: String,
    /// The earlier word.
    other: String,
  },
  /// A word that a value, which the user did not write, excludes.
  NotHere {
    /// The word.
    word: String,
  },
  /// The word does not take this form.
  Form {
    /// The word.
    word: String,
    /// The forms that it takes, as they are written.
    takes: Vec<String>,
  },
  /// The item is none that the macro is for.
  Shape {
    /// The attribute, or what the macro's author calls it.
    of: String,
    /// What it is for.
    right: String,
    /// What the item is.
    there: String,
  },
  /// There is a `=` and nothing after it.
  NoValue {
    /// The word.
    word: String,
  },
  /// The value cannot be read.
  Value {
    /// The reason.
    text: String,
  },
  /// An entry begins with something else than a word.
  NotAWord,
  /// There is nothing before a comma.
  Empty,
  /// Something stands behind a value.
  Comma,
  /// There are too many parentheses in one another.
  TooDeep,
  /// The attribute has no parentheses.
  Attribute,
  /// The author of the macro gives a word a value that cannot be read.
  Fix {
    /// The word.
    word: String,
    /// What it is given.
    value: String,
    /// The reason.
    text: String,
  },
  /// A value sets a word that a layer has hidden, so it cannot be written.
  Hidden {
    /// The word, by the name below that layer.
    word: String,
  },
  /// A value has something else for a word that a layer gives, so it cannot be written.
  Fixed {
    /// The word, by the name below that layer.
    word: String,
    /// What the layer gives it.
    value: String,
  },
  /// A value has no written form, or one that is read as something else.
  Unwritten {
    /// The word, or the type of the group.
    word: String,
  },
  /// The macro, or attrix, is wrong, and not its user.
  Mistake {
    /// What is wrong.
    text: String,
  },
}

impl Kind {
  /// The parentheses of a word are empty, and it asks for something in them.
  pub(crate) fn nothing_in(word: &str) -> Self {
    Self::Value {
      text: format!("`{word}()` names nothing"),
    }
  }

  /// The same for a word that stands in the parentheses of another one.
  pub(crate) fn form_in(
    around: &str,
    word: &str,
    entry: &Entry,
    context: Option<&'static str>,
  ) -> Self {
    match Self::form_of(word, entry, context) {
      Self::Form { word, takes } => Self::Form {
        word,
        takes: takes
          .iter()
          .map(|form| format!("{around}({form})"))
          .collect(),
      },
      kind => kind,
    }
  }

  pub(crate) fn form_of(word: &str, entry: &Entry, context: Option<&'static str>) -> Self {
    let forms = entry.takes(context);
    let paren = (!forms.has(Forms::ALONE))
      .then(|| single_required(entry, context))
      .flatten();
    let paren = match paren {
      Some(req) => format!("({req})"),
      None => "(..)".to_owned(),
    };
    let all = [
      (Forms::ALONE, ""),
      (Forms::EQ, " = .."),
      (Forms::PAREN, paren.as_str()),
    ];
    let takes = all.iter().filter(|(form, _)| forms.has(*form));
    let takes = takes.map(|(_, rest)| format!("{word}{rest}")).collect();
    Self::Form {
      word: word.to_owned(),
      takes,
    }
  }

  pub(crate) fn form(word: &str, forms: Forms) -> Self {
    let all = [
      (Forms::ALONE, ""),
      (Forms::EQ, " = .."),
      (Forms::PAREN, "(..)"),
    ];
    let takes = all.iter().filter(|(form, _)| forms.has(*form));
    let takes = takes.map(|(_, rest)| format!("{word}{rest}")).collect();
    Self::Form {
      word: word.to_owned(),
      takes,
    }
  }
}

fn single_required(entry: &Entry, context: Option<&'static str>) -> Option<String> {
  let table = entry.inside?();
  let required = table.required_words(context);
  let [(name, req, req_ctx)] = required.as_slice() else {
    return None;
  };
  let takes = req.takes(*req_ctx);
  let tail = if takes.has(Forms::EQ) {
    " = .."
  } else if takes.has(Forms::PAREN) {
    "(..)"
  } else if takes.has(Forms::ALONE) {
    ""
  } else {
    return None;
  };
  Some(format!("{name}{tail}"))
}

/// Something that is wrong, and its place.
#[derive(Clone, Debug)]
pub struct Fault {
  pub(crate) place: Place,
  pub(crate) part: Part,
  pub(crate) kind: Kind,
  pub(crate) inside: Vec<String>,
  pub(crate) near: Option<Span>,
  /// Where the word is given first, if this is a second one.
  pub(crate) first: Option<Place>,
  pub(crate) note: &'static str,
  pub(crate) hint: Option<String>,
}

impl Fault {
  /// Where it is.
  pub fn place(&self) -> &Place {
    &self.place
  }

  /// Whether it is about the word or about its value.
  pub fn part(&self) -> Part {
    self.part
  }

  /// What is wrong.
  pub fn kind(&self) -> &Kind {
    &self.kind
  }

  /// The attribute, and the words in whose parentheses it is, as the user wrote them.
  pub fn inside(&self) -> &[String] {
    &self.inside
  }

  /// The very token inside a value, where `syn` knows it.
  pub fn near(&self) -> Option<Span> {
    self.near
  }

  /// Where a word that is given twice stands first.
  pub fn first(&self) -> Option<&Place> {
    self.first.as_ref()
  }

  /// The reason or the way out, as the macro's author gives it with the rule that is broken.
  pub fn note(&self) -> Option<&'static str> {
    (!self.note.is_empty()).then_some(self.note)
  }

  /// A sentence that the macro's author has attached to this fault, if any.
  pub fn hint(&self) -> Option<&str> {
    self.hint.as_deref().filter(|hint| !hint.is_empty())
  }

  /// Attaches a sentence of the macro's author to this fault, shown in the same error at the same
  /// place.
  pub fn set_hint(&mut self, hint: impl Into<String>) {
    let hint = hint.into();
    self.hint = (!hint.is_empty()).then_some(hint);
  }

  /// The text, for a front end whose attributes stand between `open` and `close`. In Rust these
  /// are `#[` and `]`, and [`Display`](fmt::Display) writes them.
  pub fn text(&self, open: &str, close: &str) -> String {
    let mut text = self.without_note(open, close);
    if let Some(note) = self.note() {
      text.push_str(": ");
      text.push_str(note);
    }
    if let Some(hint) = self.hint() {
      if text.ends_with(['?', '.', '!']) {
        text.push(' ');
      } else {
        text.push_str("; ");
      }
      text.push_str(hint);
    }
    text
  }

  fn without_note(&self, open: &str, close: &str) -> String {
    let at = || format!("`{open}{}{close}`", self.path());
    match &self.kind {
      Kind::Unknown {
        word,
        near: Some(near),
        ..
      } => {
        format!("unknown word `{word}` in {}, did you mean `{near}`?", at())
      }
      Kind::Unknown { word, list, .. } if list.is_empty() => {
        format!("unknown word `{word}` in {}", at())
      }
      Kind::Unknown { word, list, .. } => {
        format!(
          "unknown word `{word}` in {}; it takes {}",
          at(),
          names(list, ", ")
        )
      }
      Kind::Elsewhere { word, at } => format!("`{word}` is for {at}"),
      Kind::Inside { word, around } => {
        let around: Vec<_> = around.iter().map(|word| format!("{word}(..)")).collect();
        format!("`{word}` stands in {}", names(&around, " or "))
      }
      Kind::Beside { word, around } => {
        format!("`{word}` stands beside `{around}(..)`, and not in it")
      }
      Kind::Like { word, near } => {
        format!("did you mean `{near}`? If `{word}` is a name of your own, write `\"{word}\"`")
      }
      Kind::Renamed { old, new } => format!("`{old}` is now `{new}`"),
      Kind::Feature { word, feature, of } => {
        format!("`{word}` needs the feature `{feature}` of {of}")
      }
      Kind::Twice { word } => format!("`{word}` is given twice"),
      Kind::Missing { words, because } => {
        let one_of = if words.len() > 1 { "one of " } else { "" };
        let text = format!("{one_of}{} is missing in {}", names(words, ", "), at());
        match because {
          Some(word) => format!("{text}, since `{word}` is written"),
          None => text,
        }
      }
      Kind::Needs { word, others } => {
        let one_of = if others.len() > 1 { "one of " } else { "" };
        format!("`{word}` needs {one_of}{}", names(others, ", "))
      }
      Kind::NotWith { word, other } => format!("`{word}` cannot stand beside `{other}`"),
      Kind::NotHere { word } => format!("`{word}` cannot be written here"),
      Kind::Form { takes, .. } => format!("write {}", names(takes, " or ")),
      Kind::Shape { of, right, there } => format!("{of} is for {right}, and this is {there}"),
      Kind::NoValue { word } => format!("`{word} =` has no value"),
      Kind::Value { text } => text.clone(),
      Kind::NotAWord => "expected a word".to_owned(),
      Kind::Empty => "there is nothing before this `,`".to_owned(),
      Kind::Comma => "expected `,`".to_owned(),
      Kind::TooDeep => "too many levels of parentheses".to_owned(),
      Kind::Attribute => format!("write {}", at()),
      Kind::Fix { word, value, text } => {
        format!(
          "a mistake of this macro, and not yours: it gives `{word}` the value `{value}`: {text}"
        )
      }
      Kind::Hidden { word } => {
        format!("the value sets `{word}`, which cannot be written here")
      }
      Kind::Fixed { word, value } if value.is_empty() => {
        format!("the value is without `{word}`, which this macro gives it")
      }
      Kind::Fixed { word, value } => {
        format!("the value has another `{word}` than `{value}`, which this macro gives it")
      }
      Kind::Unwritten { word } => format!("the value of `{word}` cannot be written"),
      Kind::Mistake { text } => format!("a mistake of this macro, and not yours: {text}"),
    }
  }

  /// `name(word(..))`
  fn path(&self) -> String {
    format!(
      "{}(..{}",
      self.inside.join("("),
      ")".repeat(self.inside.len())
    )
  }
}

fn names(names: &[String], between: &str) -> String {
  let ticked: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
  ticked.join(between)
}

impl fmt::Display for Fault {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.text("#[", "]"))
  }
}
