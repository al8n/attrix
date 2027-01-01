//! The two traits that reading goes through.

use syn::{Ident, parse::ParseStream};

use crate::{
  cx::Cx,
  fault::{Kind, Part},
  place::{Place, State},
  reader,
  table::{Forms, OtherTable, Table},
  write::Writer,
};

/// What follows a word.
#[derive(Clone, Copy)]
pub enum Form<'a> {
  /// Nothing.
  Alone,
  /// The input of the whole level, behind the `=`. The value ends at a comma.
  Eq(ParseStream<'a>),
  /// What is in the parentheses.
  Paren(ParseStream<'a>),
}

/// A word, and what follows it.
#[derive(Clone)]
pub struct Word<'a> {
  /// The name in the table of the group that reads it.
  pub name: &'a str,
  /// A name of the user's own, which no table has.
  pub ident: Option<&'a Ident>,
  /// What the user wrote.
  pub written: &'a str,
  /// Not [`State::No`].
  pub state: State,
  /// What follows it.
  pub form: Form<'a>,
  /// What is read of it joins what was read of it before.
  pub joins: bool,
  /// What is read of it may equal what was read of it before.
  pub same: bool,
}

impl<'a> Word<'a> {
  /// The same under another group's name.
  pub fn named(&self, name: &'a str) -> Self {
    Self {
      name,
      ..self.clone()
    }
  }

  /// Where a fault of it is. A word that nobody wrote has its level's place.
  pub(crate) fn place(&self, cx: &Cx) -> Place {
    self.state.at().cloned().unwrap_or_else(|| cx.here())
  }

  /// Reads the value, and turns an error into a fault. Nothing for the word alone.
  ///
  /// If all of the value is one group without delimiters, which is how a `macro_rules!` variable
  /// arrives, `read` gets what is in it.
  pub fn parse<T>(
    &self,
    cx: &mut Cx,
    read: impl FnOnce(ParseStream<'_>) -> syn::Result<T>,
  ) -> Option<T> {
    let (Form::Eq(input) | Form::Paren(input)) = self.form else {
      return None;
    };
    match reader::undelimited(input, read) {
      Ok(value) => Some(value),
      Err(error) => {
        let place = self.place(cx);
        let kind = Kind::Value {
          text: error.to_string(),
        };
        cx.fault_near(&place, Part::Value, kind, Some(error.span()));
        None
      }
    }
  }
}

/// A group of words, which a struct is that derives `Attrix`.
///
/// It may stand in a bound, `X: Words`. Its items are for the derive alone, and change in any
/// release.
#[diagnostic::on_unimplemented(
  message = "`{Self}` is no group of words",
  label = "this type has no words",
  note = "a struct that derives `Attrix` is one if it has no `on = ..`, and so are an `Option` and a \
          `Box` of it"
)]
pub trait Words: Sized + Clone {
  /// The table as it is written: a literal alone, since what it borrows has to live for ever.
  #[doc(hidden)]
  const RAW: Table;
  /// [`RAW`](Self::RAW), checked.
  #[doc(hidden)]
  const TABLE: Table;
  /// Whoever evaluates it has the tables checked of what stands in the parentheses of its words.
  #[doc(hidden)]
  const INNER: () = ();
  /// One of its words has to be there.
  #[doc(hidden)]
  const REQUIRED: bool;
  #[doc(hidden)]
  type Draft: Default + Clone;
  /// Reads one word. Its form is one that the table gives it.
  #[doc(hidden)]
  fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx);
  /// Of one word, or of the first that is written.
  #[doc(hidden)]
  fn words_state(draft: &Self::Draft, name: Option<&str>) -> State;
  /// `None` only if there is a fault that says why.
  #[doc(hidden)]
  fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self>;
  /// Writes what the user writes for it. What reading cannot give is a fault.
  #[doc(hidden)]
  fn words_write(&self, out: &mut Writer, cx: &mut Cx);
}

/// What has a group of words: the group itself, and a struct with `#[attrix(on = ..)]`, whose words
/// are in a group beside it.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
  message = "`{Self}` has no words",
  label = "this type has no words",
  note = "a struct that derives `Attrix` has"
)]
pub trait Grouped {
  type Group: Words;
}

impl<G: Words> Grouped for G {
  type Group = G;
}

/// What a word may hold.
///
/// A new one is made with `attrix::kind!`. The items of the trait are for that macro and for
/// the derive alone, and change in any release.
#[diagnostic::on_unimplemented(
  message = "`{Self}` is no value of a word",
  label = "attrix cannot read this type",
  note = "a struct that derives `Attrix` is one if it has no `on = ..`; for any other type, write one with `attrix::kind!`"
)]
pub trait Value: Sized + Clone {
  #[doc(hidden)]
  const FORMS: Forms;
  /// The word has to be there.
  #[doc(hidden)]
  const REQUIRED: bool = true;
  /// It may stand several times.
  #[doc(hidden)]
  const REPEATS: bool = false;
  /// In a list it always stands in parentheses.
  #[doc(hidden)]
  const LISTED: bool = false;
  /// Of a struct: the word that `= value` sets.
  #[doc(hidden)]
  const MAIN: Option<&'static str> = None;
  /// The words of its parentheses, if it holds a group.
  #[doc(hidden)]
  const INSIDE: Option<OtherTable> = None;
  /// It holds words, so that several of it can be joined.
  #[doc(hidden)]
  const JOINS: bool = false;
  /// Whoever evaluates it has the table checked of what stands in the parentheses.
  #[doc(hidden)]
  const TABLES: () = ();
  #[doc(hidden)]
  type Draft: Default + Clone;
  /// Reads the word once more. Its form is one of [`FORMS`](Self::FORMS).
  #[doc(hidden)]
  fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx);
  /// How many times it has been read, for what may stand several times.
  #[doc(hidden)]
  fn value_nth(_: &Self::Draft) -> u16 {
    0
  }
  #[doc(hidden)]
  fn value_state(draft: &Self::Draft) -> State;
  /// The places of those that were read into it after the first.
  #[doc(hidden)]
  fn value_also(_: &Self::Draft) -> Vec<Place> {
    Vec::new()
  }
  /// `None` only if there is a fault that says why.
  #[doc(hidden)]
  fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self>;
  /// Writes the word in its shortest form, or nothing if that means the same.
  #[doc(hidden)]
  fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx);
}

/// What a field with `#[attrix(rest)]` may hold: [`Named`](crate::Named), or a map.
///
/// Its items are for the derive alone, and change in any release.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot hold words under names of the user's",
  label = "this type takes no `rest`",
  note = "`Named<V>` does, and so do `BTreeMap` and `HashMap` with names as their keys"
)]
pub trait Rest: Value {
  /// The forms of one word of it.
  #[doc(hidden)]
  const ENTRY: Forms;
  /// The words in the parentheses of one.
  #[doc(hidden)]
  const AROUND: Option<OtherTable>;
  /// Reads one word, whose name is the user's.
  #[doc(hidden)]
  fn rest_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx);
  #[doc(hidden)]
  fn rest_write(&self, out: &mut Writer, cx: &mut Cx);
}
