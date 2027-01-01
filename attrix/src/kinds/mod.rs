//! The kinds of values that attrix has itself.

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
pub use syntax::bare_or_quoted;
pub use text::Text;
pub use typed::Typed;
pub use words_of::WordsOf;
