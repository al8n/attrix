//! Lifetimes, types and constants as the parameters of a group.
#![allow(dead_code)]

mod common;

use std::{borrow::Cow, collections::BTreeMap, marker::PhantomData};

use attrix::{Attrix, Bounds, Each, Flag, Func, List, Named, Text, Typed, Value, Words};
use common::*;
use syn::Ident;

// One of a kind, which no word uses.
#[derive(Attrix, Clone, Debug)]
struct OneLifetime<'a> {
  on: Flag,
  #[attrix(skip)]
  marker: PhantomData<&'a ()>,
}

#[derive(Attrix, Clone, Debug)]
struct OneType<T: Clone> {
  on: Flag,
  #[attrix(skip)]
  marker: PhantomData<T>,
}

#[derive(Attrix, Clone, Debug)]
struct OneConstant<const N: usize> {
  on: Flag,
}

#[derive(Attrix, Clone, Debug)]
enum OneOf<'a, T: Clone, const N: usize> {
  Word,
  #[attrix(skip)]
  Other(&'a T),
}

#[test]
fn a_parameter_that_no_word_has() {
  assert!(read::<OneLifetime<'_>>("on").expect("right").on.0);
  assert!(read::<OneType<String>>("on").expect("right").on.0);
  assert!(read::<OneConstant<3>>("on").expect("right").on.0);
  assert!(matches!(
    read::<OneOf<'_, String, 3>>("word"),
    Ok(OneOf::Word)
  ));
}

fn borrowed<'a>(text: Option<Text>) -> Cow<'a, str> {
  text.map_or(Cow::Borrowed("none"), |text| Cow::Owned(text.value()))
}

/// All of them, with bounds, defaults and a `where` clause.
#[derive(Attrix, Clone, Debug)]
#[attrix(name = x, contexts(on_type = "a type", on_field = "a field"))]
struct Inner<'a, 'b: 'a, T: Value + 'a = Flag, U = u8, const N: usize = 4, const ON: bool = true>
where
  T: std::fmt::Debug,
  U: Value + From<u8>,
  for<'x> &'x U: std::fmt::Debug,
{
  value: Option<T>,
  #[attrix(default = U::from(N as u8))]
  size: U,
  #[attrix(default = ON, only(on_field))]
  on: bool,
  #[attrix(map(type = Option<Text>, fn = borrowed))]
  text: Cow<'a, str>,
  #[attrix(map(type = Option<u8>, fn = |len| [len.unwrap_or(1); N]))]
  lens: [u8; N],
  #[attrix(skip)]
  marker: PhantomData<&'b T>,
}

#[derive(Attrix, Clone, Debug)]
enum Pick<'a, T: Value, const N: usize = 2>
where
  T: std::fmt::Debug,
{
  Unit,
  Tuple(T),
  Fields {
    value: T,
    #[attrix(skip, default = [0; N])]
    array: [u8; N],
  },
  #[attrix(flatten)]
  Flat(Flat<T, N>),
  #[attrix(skip)]
  Kept(&'a [T; N]),
}

#[derive(Attrix, Clone, Debug)]
struct Flat<T: Value, const N: usize> {
  flat: Option<T>,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(key = name)]
struct Entry<'a, T: Value, const N: usize> {
  name: Option<Ident>,
  value: Option<T>,
  #[attrix(skip)]
  marker: PhantomData<&'a [T; N]>,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(name = x, contexts(on_type = "a type", on_field = "a field"))]
struct Outer<'a, T: Value, X: Words = (), const N: usize = 3>
where
  T: std::fmt::Debug,
{
  #[attrix(flatten)]
  inner: Inner<'a, 'a, T, u8, N, false>,
  #[attrix(flatten)]
  extra: X,
  pick: Option<Pick<'a, T, N>>,
  #[attrix(join)]
  entry: Each<Entry<'a, T, N>>,
  list: List<u8>,
  boxed: Option<Box<Outer<'a, T, X, N>>>,
  #[attrix(rest)]
  others: Named<T>,
}

#[derive(Attrix, Clone, Debug)]
struct Extra {
  more: Flag,
}
attrix::check!(Outer<'static, u32, Extra, 7>);

#[test]
fn all_kinds_of_parameters_together() {
  for text in [
    "value = 1 , size = 2 , on = true , text = \"a\"",
    "more , pick = unit , entry (value = 1) , entry (name = a , value = 2) , list = 3",
    "pick (tuple = 1)",
    "pick (fields (value = 1))",
    "pick (flat = 2) , boxed (value = 3 , other = 1) , other = 4",
  ] {
    let read = read_in::<Outer<'_, u32, Extra, 2>>("on_field", text);
    let value = read.unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
    assert_eq!(value.inner.lens, [1, 1]);
  }
  let value = read_in::<Outer<'_, u32>>(
    "on_field",
    "entry(value = 1), entry(name = a), text = \"a\"",
  );
  let value = value.expect("right");
  assert_eq!(
    (value.entry.0.len(), value.inner.size, value.inner.on),
    (2, 3, false)
  );
  assert_eq!(value.inner.text, "a");
  let joined = "entry(value = 1), entry(value = 2)";
  let twice = ["`value` is given twice"];
  assert_eq!(
    read_in::<Outer<'_, u32>>("on_type", joined).expect_err("wrong"),
    twice
  );
  let only = ["`on` is for a field"];
  assert_eq!(
    read_in::<Outer<'_, u32>>("on_type", "on = true").expect_err("wrong"),
    only
  );
}

#[derive(Attrix, Clone, Debug)]
#[attrix(name = x, default)]
struct WithDefault<'a, T: Value + Default, const N: usize>
where
  T: std::fmt::Debug,
{
  size: u8,
  #[attrix(flatten)]
  flat: Flat<T, N>,
  #[attrix(rest)]
  map: BTreeMap<String, T>,
  #[attrix(skip)]
  array: Option<&'a [T; N]>,
}

impl<T: Value + Default + std::fmt::Debug, const N: usize> Default for WithDefault<'_, T, N> {
  fn default() -> Self {
    Self {
      size: N as u8,
      flat: Flat {
        flat: Some(T::default()),
      },
      map: BTreeMap::new(),
      array: None,
    }
  }
}

#[test]
fn a_default_of_the_whole_struct() {
  let value = read::<WithDefault<'_, u32, 5>>("other = 2").expect("right");
  assert_eq!((value.size, value.flat.flat), (5, Some(0)));
  assert_eq!(write(&value).as_deref(), Ok("other = 2"));
  let value = read::<WithDefault<'_, u32, 5>>("size = 1, flat = 3").expect("right");
  assert_eq!(write(&value).as_deref(), Ok("size = 1 , flat = 3"));
  let attr: syn::Attribute = syn::parse_quote!(#[x(size = 2)]);
  let at = p::Span::call_site();
  let value = WithDefault::<u32, 5>::from_attributes(at, &[attr]).expect("right");
  assert_eq!(value.size, 2);
}

#[derive(Attrix, Clone, Debug)]
struct Values {
  ty: List<syn::Type>,
  bound: Bounds,
  args: Option<Typed>,
  with: Option<Func>,
  on: Flag,
}

#[test]
fn what_a_user_writes_as_a_value() {
  for ty in [
    "&'a str",
    "Page<'static, T, 16>",
    "Page<'static, T, { N + 1 }, 'x', -1, true>",
    "Map<K, Vec<Option<V>>>",
    "[[u8; N]; { N * 2 }]",
    "T::Item",
    "<T as Tr<'a, U, 3>>::Out<'b, { N }>",
    "dyn for<'a> Fn(&'a T, Page<'a, T, N>) -> Map<A, B> + Send + 'static",
    "for<'a> fn(&'a T) -> &'a [u8; N]",
    "impl Iterator<Item = (A, B)>",
  ] {
    let plain = format!("ty = {ty}, on");
    let of = |text: &str| {
      let values = read::<Values>(text).unwrap_or_else(|faults| panic!("{text}: {faults:?}"));
      assert!(values.on.0, "{text}");
      write(&values).expect("it can be written")
    };
    let same = of(&plain);
    // How a token is spaced is not the point.
    assert_eq!(same.replace(' ', ""), plain.replace(' ', ""));
    assert_eq!(of(&format!("ty = {ty:?}, on")), same);
    let two = of(&format!("ty({ty}, Map<A, B>), on"));
    assert_eq!(of(&format!("ty({ty:?}, \"Map<A, B>\"), on")), two);
    let args = of(&format!("args(a: {ty}, b: Map<A, B>), on"));
    assert_eq!(of(&format!("args(a: {ty:?}, b: Map<A, B>), on")), args);
  }
  for bound in [
    "T: Copy + 'a",
    "'a: 'b + 'c",
    "for<'a> F: Fn(&'a T, [u8; N]) -> Map<A, B>",
    "Page<'static, T, { N + 1 }>: Tr<A, Out = B>",
    "T::Item: ?Sized",
  ] {
    let values = |text: &str| read::<Values>(text).expect(text).bound;
    let one = values(&format!("bound = {bound}, on"));
    assert_eq!(
      (one.0.len(), &one),
      (1, &values(&format!("bound = {bound:?}, on")))
    );
    let two = values(&format!("bound({bound}, U: A<B, C>)"));
    assert_eq!(
      (two.0.len(), &two),
      (2, &values(&format!("bound = \"{bound}, U: A<B, C>\"")))
    );
  }
  for func in [
    "Page::<'static, T, 16>::new",
    "<T as Tr<A, B>>::make::<{ N + 1 }>",
  ] {
    let text = format!("with = {func:?}, on");
    assert!(read::<Values>(&text).expect("right").with.is_some());
    assert!(read::<Values>(&text.replace('"', "")).expect("right").on.0);
  }
}

/// A default may name a parameter before it.
#[derive(Attrix, Clone, Debug)]
struct Pair<'a, T: Value = u32, U: Value = T, const N: usize = 2> {
  first: Option<T>,
  second: Option<U>,
  #[attrix(skip)]
  rest: PhantomData<&'a [u8; N]>,
}

#[derive(Attrix, Clone, Debug)]
enum OneOfPair<T: Value = u32, U: Value = T> {
  First { a: T },
  Second { b: U },
}

#[test]
fn a_default_that_names_another_parameter() {
  let pair: Pair<'_> = read("first = 1, second = 2").expect("right");
  assert_eq!((pair.first, pair.second), (Some(1), Some(2)));
  assert!(matches!(
    read::<OneOfPair>("second(b = 2)"),
    Ok(OneOfPair::Second { b: 2 })
  ));
}
