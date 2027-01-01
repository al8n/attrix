//! The kinds of values that attrix has itself.

mod arg;
mod collect;
mod each;
mod flag;
mod given;
mod list;
mod number;
mod plain;
mod syntax;
mod text;

pub use arg::{Arg, Func};
pub use each::Each;
pub use flag::{Flag, Switch};
pub use given::Given;
pub use list::List;
pub use syntax::bare_or_quoted;
pub use text::Text;
