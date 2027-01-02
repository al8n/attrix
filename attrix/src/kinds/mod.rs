//! The kinds of values that attrix has itself.

/// `Debug` and `Eq` by the tokens, for a list of syntax. The types of `syn` have them only with its
/// feature `extra-traits`, whose price everybody would pay who depends on attrix.
macro_rules! by_tokens {
  ($ty:ident, |$all:ident| $tokens:expr) => {
    impl std::fmt::Debug for $ty {
      fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let $all = &self.0;
        let all = $tokens;
        f.debug_tuple(stringify!($ty))
          .field(&format_args!("{all}"))
          .finish()
      }
    }

    impl PartialEq for $ty {
      fn eq(&self, other: &Self) -> bool {
        let text = |$all: &Self| {
          let $all = &$all.0;
          $tokens.to_string()
        };
        text(self) == text(other)
      }
    }

    impl Eq for $ty {}
  };
}

mod any;
mod arg;
mod bounds;
mod collect;
mod each;
mod flag;
mod given;
mod list;
mod maps;
mod named;
mod number;
mod plain;
mod runtime;
mod syntax;
mod text;
mod typed;
mod words_of;

pub use any::Any;
pub use arg::{Arg, Func};
pub use bounds::{Attrs, Bounds};
pub use each::Each;
pub use flag::{Flag, Switch};
pub use given::Given;
pub use list::List;
pub use maps::Key;
pub use named::Named;
pub use runtime::{Runtime, runtime};
pub use syntax::bare_or_quoted;
pub use text::Text;
pub use typed::Typed;
pub use words_of::WordsOf;
