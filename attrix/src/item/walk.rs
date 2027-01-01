//! The ways into an item, and what the written code calls for each.

use proc_macro2::TokenStream;
use syn::Attribute;

use crate::{
  cx::Cx,
  group::table_of,
  input::{read_args_of, read_attributes_of},
  item::{At, Item, Take, syn_items::is_called},
  place::Place,
  read::Words,
};

fn begin<'i, I: Item>(item: &'i I, name: &'static str, cx: &mut Cx) -> At<'i, I> {
  let first = cx.reserve(item.count(), item.name_span());
  At {
    item,
    index: 0,
    place: Place::new(first, Vec::new()),
    name,
  }
}

/// Reads an item with its elements.
pub fn read_item<I: Item, T: Take<I>>(item: &I, name: &'static str, cx: &mut Cx) -> Option<T> {
  T::take(&begin(item, name, cx), cx)
}

/// The same, and all faults are one error.
pub fn from_item<I: Item, T: Take<I>>(item: &I, name: &'static str) -> syn::Result<T> {
  let mut cx = Cx::default();
  let value = read_item(item, name, &mut cx);
  cx.finish(value)
}

/// Reads an item whose words are the arguments of an attribute macro.
pub fn read_args<I: Item, T: Take<I>>(
  args: TokenStream,
  item: &I,
  name: &'static str,
  cx: &mut Cx,
) -> Option<T> {
  let at = begin(item, name, cx);
  let old = cx.args.replace(args);
  let value = T::take(&at, cx);
  cx.args = old;
  value
}

/// The same, and all faults are one error.
pub fn from_args<I: Item, T: Take<I>>(
  args: TokenStream,
  item: &I,
  name: &'static str,
) -> syn::Result<T> {
  let mut cx = Cx::default();
  let value = read_args(args, item, name, &mut cx);
  cx.finish(value)
}

/// Reads the words of an item, which are those of the struct `T`.
pub fn words<G: Words, I: Item, T: Take<I>>(
  at: &At<'_, I>,
  names: &[&str],
  context: Option<&'static str>,
  cx: &mut Cx,
) -> Option<G> {
  let args = cx.args.take();
  let context = context.unwrap_or(cx.context());
  cx.in_context(context, |cx| {
    cx.above_of(T::levels, |cx| match args {
      Some(args) => read_args_of(names, &at.place, args, cx),
      None => read_attributes_of(names, &at.place, at.item.attrs(), cx),
    })
  })
}

/// Reads the elements of an item whose own words are `G`.
pub fn elements<G: Words, I: Item, R>(cx: &mut Cx, read: impl FnOnce(&mut Cx) -> R) -> R {
  cx.under((table_of::<G>(), I::WHAT), read)
}

/// Takes the attributes of these names off.
pub fn take_off<I: Item>(item: &mut I, names: &[&str]) {
  item.attrs_mut().retain(|attr| !is_one_of(attr, names));
}

/// Whether an attribute has one of the names.
pub fn is_one_of(attr: &Attribute, names: &[&str]) -> bool {
  names.iter().any(|name| is_called(attr, name))
}
