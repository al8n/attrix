//! The kinds of values that attrix has itself.

mod any;
mod arg;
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

pub use any::Any;
pub use arg::{Arg, Func};
pub use each::Each;
pub use flag::{Flag, Switch};
pub use given::Given;
pub use list::List;
pub use maps::Key;
pub use named::Named;
pub use syntax::bare_or_quoted;
pub use text::Text;
