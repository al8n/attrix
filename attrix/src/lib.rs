#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod alike;
mod check;
#[allow(missing_docs)]
mod choice;
mod cx;
// Its names are for the written code, and the docs do not show them.
#[allow(missing_docs)]
mod draft;
mod fault;
mod group;
mod input;
#[allow(missing_docs)]
mod item;
mod kind;
mod kinds;
mod near;
mod option;
mod place;
mod read;
mod reader;
#[allow(missing_docs)]
mod short;
#[allow(missing_docs)]
mod table;
pub mod test;
#[allow(missing_docs)]
mod through;
mod used;
mod write;

#[cfg(doctest)]
mod doctests;

pub use alike::nearest;
pub use attrix_derive::Attrix;
pub use cx::Cx;
pub use fault::{Fault, Kind, Part};
pub use input::{check_fixes, read_attributes, read_group};
pub use item::{At, Body, Docs, Fields, Item, Param, Params, Style, Take};
pub use kinds::{
  Any, Arg, Attrs, Bounds, Each, Flag, Func, Given, Key, List, Named, Runtime, Switch, Text, Typed,
  WordsOf, bare_or_quoted,
};
pub use place::Place;
pub use read::{Rest, Value, Words};
pub use syn;
pub use used::{Used, is_item, name_self, where_clause};
pub use write::write_group;

/// What the written code names. It changes in any release.
#[doc(hidden)]
pub mod __private {
  pub use crate::{
    choice::{Choice, one_of, write_flat_variant, write_variant},
    draft::{Nested, Slot},
    group::{finish_group, finish_group_or, finish_or, read, rules, state, table_at, table_of},
    input::is_one_of,
    item::{
      HasRuntime, Levels, Root, RuntimeCheck, Shapes, carry, carry_rest, elements, from_args,
      from_item, has_args, read_args, read_item, shape, take_off, words,
    },
    kinds::runtime,
    place::State,
    read::{Form, Grouped, Word},
    short::{Short, write_short},
    table::{Entry, Feature, Forms, Group, Link, OtherTable, Rule, Step, Table},
    through::{Raw, With, finish_map, write_no_word, write_none},
    write::{
      Writer, group as write_flat, group_or as write_flat_or, nested as write_nested,
      rest as write_rest, value as write_value, word as write_word,
    },
  };
  pub use proc_macro2::{Span, TokenStream};
  pub use std::vec::Vec;
}

/// Has the words of a group checked where it is written.
///
/// Two words of one name do not compile. For a group with a parameter that shows only where the
/// parameter is settled, and `cargo check` looks there only if this names the very type:
///
/// ```
/// attrix::check!(());
/// ```
#[macro_export]
macro_rules! check {
  ($group:ty) => {
    const _: () = {
      let _ = &<<$group as $crate::__private::Grouped>::Group as $crate::Words>::TABLE;
      <<$group as $crate::__private::Grouped>::Group as $crate::Words>::INNER
    };
  };
}
