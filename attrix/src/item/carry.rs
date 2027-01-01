//! Attributes that the macro hands on.

use syn::Attribute;

use crate::{
  input::is_one_of,
  item::{At, Item},
};

/// Those that are called so, in their order.
pub fn carry<I: Item>(at: &At<'_, I>, names: &[&str]) -> Vec<Attribute> {
  let is_one = |attr: &&Attribute| is_one_of(attr, names);
  at.item.attrs().iter().filter(is_one).cloned().collect()
}

/// Those that are not, and that no part holds.
pub fn carry_rest<I: Item>(
  at: &At<'_, I>,
  names: &[&[&str]],
  held: &[fn(&Attribute) -> bool],
) -> Vec<Attribute> {
  let is_one = |attr: &&Attribute| {
    !names.iter().any(|names| is_one_of(attr, names)) && !held.iter().any(|holds| holds(attr))
  };
  at.item.attrs().iter().filter(is_one).cloned().collect()
}
