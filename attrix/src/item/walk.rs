//! The ways into an item, and what the written code calls for each.

use proc_macro2::TokenStream;

use crate::{
  cx::Cx,
  group::table_of,
  input::{is_one_of, read_args_of, read_attributes_of},
  item::{At, Item, Root, RuntimeCheck, Take},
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
pub fn read_item<'a, I: Item, T: Take<I>>(item: &'a I, name: &'static str, cx: &mut Cx) -> Option<T>
where
  RuntimeCheck<'a>: Root<T>,
{
  T::take(&begin(item, name, cx), cx)
}

/// The same, and all faults are one error.
pub fn from_item<'a, I: Item, T: Take<I>>(item: &'a I, name: &'static str) -> syn::Result<T>
where
  RuntimeCheck<'a>: Root<T>,
{
  let mut cx = Cx::default();
  let value = read_item(item, name, &mut cx);
  cx.finish(value)
}

/// Reads an item whose words are the arguments of an attribute macro.
pub fn read_args<'a, I: Item, T: Take<I>>(
  args: TokenStream,
  item: &'a I,
  name: &'static str,
  cx: &mut Cx,
) -> Option<T>
where
  RuntimeCheck<'a>: Root<T>,
{
  let at = begin(item, name, cx);
  let old = cx.args.replace(args);
  let value = T::take(&at, cx);
  cx.args = old;
  value
}

/// The same, and all faults are one error.
pub fn from_args<'a, I: Item, T: Take<I>>(
  args: TokenStream,
  item: &'a I,
  name: &'static str,
) -> syn::Result<T>
where
  RuntimeCheck<'a>: Root<T>,
{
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

/// Whether the words of the item that is read next are the arguments of a macro. Its attributes are
/// then left to another call.
pub fn has_args(cx: &Cx) -> bool {
  cx.args.is_some()
}
