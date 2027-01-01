//! Attributes that the macro hands on.

use syn::Attribute;

use crate::item::{At, Item, syn_items::is_called};

/// Those that are called so, in their order.
pub fn carry<I: Item>(at: &At<'_, I>, names: &[&str]) -> Vec<Attribute> {
  let is_one = |attr: &&Attribute| names.iter().any(|name| is_called(attr, name));
  at.item.attrs().iter().filter(is_one).cloned().collect()
}

/// Those that are not, and that no part holds.
pub fn carry_rest<I: Item>(
  at: &At<'_, I>,
  names: &[&str],
  held: &[fn(&Attribute) -> bool],
) -> Vec<Attribute> {
  let is_one = |attr: &&Attribute| {
    !names.iter().any(|name| is_called(attr, name)) && !held.iter().any(|holds| holds(attr))
  };
  at.item.attrs().iter().filter(is_one).cloned().collect()
}
