//! Items that are read whole.
#![allow(dead_code)]

use attrix::{
  At, Attrix, Body, Cx, Docs, Fields, Flag, Item, List, Param, Params, Place, Style, Take, syn,
};
use proc_macro2::Span;
use quote::ToTokens;
use syn::{
  Attribute, DeriveInput, Expr, Generics, Ident, Member, Type, TypeParamBound, Visibility,
  parse_quote, parse_str,
};

#[derive(Attrix, Debug)]
#[attrix(
  name = view,
  on = DeriveInput,
  no_runtime,
  shapes(struct(named, unit), enum),
  context = on_type
)]
struct Input {
  #[attrix(item)]
  ident: Ident,
  #[attrix(item)]
  vis: Visibility,
  #[attrix(item)]
  generics: Generics,
  #[attrix(item)]
  body: Body<Variant, Field>,
  #[attrix(item)]
  docs: Docs,
  #[attrix(carry(cfg, allow))]
  carried: Vec<Attribute>,
  #[attrix(carry)]
  others: Vec<Attribute>,
  /// A word of the type of a part.
  other: Option<Ident>,
  only: Option<List<Ident>>,
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::Variant, context = on_variant)]
struct Variant {
  #[attrix(item)]
  ident: Ident,
  #[attrix(item)]
  fields: Fields<Field>,
  #[attrix(item)]
  number: Option<Expr>,
  skip: Flag,
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = syn::Field, context = on_field)]
struct Field {
  #[attrix(item)]
  at: Place,
  #[attrix(item)]
  member: Member,
  #[attrix(item)]
  ty: Type,
  #[attrix(flatten)]
  words: FieldWords,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_type = "a type", on_variant = "a variant", on_field = "a field"))]
struct FieldWords {
  #[attrix(only(on_field))]
  rename: Option<Ident>,
  get: Flag,
}

fn read(text: &str) -> Result<Input, Vec<String>> {
  Input::from_item(&parse_str(text).expect("an item")).map_err(texts)
}

fn texts(error: syn::Error) -> Vec<String> {
  error.into_iter().map(|one| one.to_string()).collect()
}

fn faults(text: &str) -> Vec<String> {
  read(text).expect_err("it is wrong")
}

fn tokens(all: &[impl ToTokens]) -> Vec<String> {
  let all = all.iter().map(|one| one.to_token_stream().to_string());
  all.collect()
}

#[test]
fn a_struct() {
  let input = read(
    "/// One.
     ///  Two.
     #[cfg(a)] #[derive(Clone)] #[doc(hidden)] #[view(other = Map, only(a, b))] #[allow(b)]
     pub struct Words<'a, T> { #[view(rename = b)] a: &'a T, #[view(get)] c: u8 }",
  )
  .expect("right");
  assert_eq!(input.ident, "Words");
  assert!(matches!(input.vis, Visibility::Public(_)));
  assert_eq!(input.generics.params.len(), 2);
  assert_eq!(input.docs.0, ["One.", " Two."]);
  assert_eq!(tokens(&input.carried), ["# [cfg (a)]", "# [allow (b)]"]);
  // Neither its own, nor what another field names, nor the lines of the docs.
  assert_eq!(
    tokens(&input.others),
    ["# [derive (Clone)]", "# [doc (hidden)]"]
  );
  assert_eq!(input.other.expect("given"), "Map");
  assert_eq!(input.only.expect("given").0.len(), 2);
  let Body::Struct(fields) = input.body else {
    panic!("a struct")
  };
  assert_eq!((fields.style, fields.len()), (Style::Named, 2));
  let all: Vec<_> = fields.iter().collect();
  assert_eq!(all[0].ty.to_token_stream().to_string(), "& 'a T");
  assert_eq!(all[0].words.rename.as_ref().expect("given"), "b");
  assert!(all[1].words.get.0);
  // The type is 0, and its parameters are 1 and 2.
  assert_eq!((all[0].at.item(), all[1].at.item()), (3, 4));
}

#[test]
fn an_enum() {
  let input = read(
    "enum E { #[view(skip)] A = 1, B(u8, #[view(get)] u16), C { #[view(rename = d)] c: u8 } }",
  )
  .expect("right");
  let Body::Enum(variants) = input.body else {
    panic!("an enum")
  };
  let [a, b, c] = &variants[..] else {
    panic!("three")
  };
  assert!(a.skip.0 && a.number.is_some() && a.fields.is_empty());
  let styles = [a, b, c].map(|one| one.fields.style);
  assert_eq!(styles, [Style::Unit, Style::Tuple, Style::Named]);
  assert!(matches!(&b.fields.all[1].member, Member::Unnamed(index) if index.index == 1));
  assert!(b.fields.all[1].words.get.0);
  // 0 is the type, 1 is `A`, 2 is `B` with 3 and 4, 5 is `C` with 6.
  assert_eq!(b.fields.all[0].at.item(), 3);
  assert_eq!(c.fields.all[0].at.item(), 6);
}

#[test]
fn all_faults_come_at_once_in_the_order_of_the_source() {
  assert_eq!(
    faults(
      "#[view(ohter = A)] enum E { #[view(skpi)] A(#[view(gte)] u8), B { #[view(renam = b)] b: u8 } }"
    ),
    [
      "unknown word `ohter` in `#[view(..)]`, did you mean `other`?",
      "unknown word `skpi` in `#[view(..)]`, did you mean `skip`?",
      "unknown word `gte` in `#[view(..)]`, did you mean `get`?",
      "unknown word `renam` in `#[view(..)]`, did you mean `rename`?",
    ]
  );
}

/// A kind reads its parentheses itself, and `syn` alone sees what it leaves in them.
#[derive(Attrix)]
#[attrix(name = view, on = syn::Field, no_runtime)]
struct Typed {
  ty: Option<Type>,
}

#[test]
fn a_fault_hides_none_of_another_item() {
  #[derive(Attrix)]
  #[attrix(name = view, on = DeriveInput, no_runtime)]
  struct Outer {
    #[attrix(item)]
    fields: Fields<Typed>,
    skip: Flag,
  }
  let item = parse_str("#[view(bad)] struct S { #[view(ty = [u8 8])] x: u8 }");
  let all = Outer::from_item(&item.expect("an item"));
  let all = all.map(|_| ()).map_err(texts);
  assert_eq!(all.expect_err("it is wrong").len(), 2);
  // In one attribute it is what the fault before it has left.
  let field = parse_quote!(#[view(bad = [u8 8])] x: u8);
  let all = Typed::from_item(&field).map(|all| all.ty);
  assert_eq!(all.map_err(texts).expect_err("it is wrong").len(), 1);
}

#[test]
fn a_word_of_another_item() {
  assert_eq!(
    faults("#[view(rename = a)] struct S { #[view(only(a))] a: u8 }"),
    ["`rename` is for a field", "`only` is for a type"]
  );
  assert_eq!(
    faults("enum E { #[view(other = a)] A(#[view(skip)] u8) }"),
    ["`other` is for a type", "`skip` is for a variant"]
  );
}

/// The words of a type are all in a group, which names the contexts and what is elsewhere.
#[derive(Attrix, Clone, Debug)]
#[attrix(
  contexts(on_type = "the type", on_field = "one field"),
  elsewhere(Serde = "another macro")
)]
struct TypeWords {
  get: Option<Get>,
}

#[derive(Attrix, Clone, Debug)]
struct Get {
  #[attrix(only(on_field))]
  name: Option<Ident>,
  copy: Flag,
}

#[derive(Attrix, Clone, Debug)]
struct Serde {
  tag: Flag,
}

#[derive(Attrix, Debug)]
#[attrix(name = view, on = DeriveInput, no_runtime, context = on_type)]
struct Flat {
  #[attrix(flatten)]
  words: TypeWords,
}

#[test]
fn a_flattened_group_names_the_places() {
  let read = |text: &str| Flat::from_item(&parse_str(text).expect("an item"));
  let wrong = read("#[view(get(name = a), tag)] struct A;").map_err(texts);
  assert_eq!(
    wrong.expect_err("it is wrong"),
    ["`name` is for one field", "`tag` is for another macro"]
  );
  assert!(read("#[view(get(copy))] struct A;").is_ok());
}

/// It has no words, and says whose the words are.
#[derive(Attrix)]
#[attrix(name = view, on = syn::Field, no_runtime, elsewhere(Serde = "another macro"))]
struct Plain {
  #[attrix(item)]
  ty: Type,
}

#[test]
fn an_item_without_words_names_the_places() {
  let read = |field| Plain::from_item(&field).map(|all| all.ty.to_token_stream().to_string());
  let wrong = read(parse_quote!(#[view(tag)] a: u8)).map_err(texts);
  assert_eq!(wrong, Err(vec!["`tag` is for another macro".to_owned()]));
  assert_eq!(
    read(parse_quote!(a: u8)).map_err(texts),
    Ok("u8".to_owned())
  );
}

#[test]
fn shapes() {
  for (text, fault) in [
    (
      "struct A(u8);",
      "`#[view]` is for a struct with named fields or a unit struct or an enum, and this is a \
       tuple struct",
    ),
    (
      "union A { a: u8 }",
      "`#[view]` is for a struct with named fields or a unit struct or an enum, and this is a union",
    ),
  ] {
    assert_eq!(faults(text), [fault], "{text}");
  }

  #[derive(Attrix)]
  #[attrix(
    name = view,
    on = DeriveInput,
    no_runtime,
    shapes(enum(newtype, unit, not_empty), subject = "`View`", note = "write a struct"),
  )]
  struct Enum {
    #[attrix(item)]
    variants: Vec<Ident2>,
  }

  #[derive(Attrix)]
  #[attrix(on = syn::Variant)]
  struct Ident2 {
    #[attrix(item)]
    ident: Ident,
  }

  let read =
    |text: &str| Enum::from_item(&parse_str(text).expect("an item")).map(|all| all.variants.len());
  assert_eq!(read("enum A { A, B(u8) }").map_err(texts), Ok(2));
  for (text, faults) in [
    (
      "enum A {}",
      &["`View` is for an enum with variants, and this is one without any: write a struct"][..],
    ),
    (
      "struct A;",
      &["`View` is for an enum, and this is a struct: write a struct"],
    ),
    (
      "enum A { A, B(), C { c: u8 } }",
      &[
        "`View` is for a tuple variant of one field or a unit variant, and this is one with 0 fields: \
         write a struct",
        "`View` is for a tuple variant of one field or a unit variant, and this is a variant with \
         named fields: write a struct",
      ],
    ),
  ] {
    let there = read(text).map_err(texts);
    assert_eq!(there.expect_err("it is wrong"), faults, "{text}");
  }

  // The others are read all the same.
  #[derive(Attrix, Debug)]
  #[attrix(name = view, on = DeriveInput, no_runtime, shapes(enum(unit)))]
  struct Words {
    #[attrix(item)]
    variants: Vec<Variant>,
  }
  let wrong = Words::from_item(&parse_quote!(
    enum A {
      A(u8),
      #[view(skpi)]
      B,
    }
  ));
  assert_eq!(wrong.map_err(texts).expect_err("it is wrong").len(), 2);
}

#[derive(Attrix)]
#[attrix(name = view, on = DeriveInput, no_runtime)]
struct OfStruct {
  #[attrix(item)]
  types: Fields<Type>,
}

#[derive(Attrix)]
#[attrix(name = view, on = DeriveInput, no_runtime)]
struct OfEnum {
  #[attrix(item)]
  variants: Vec<syn::Variant>,
  #[attrix(item)]
  nothing: Vec<()>,
}

#[test]
fn elements_that_are_parts() {
  let of_struct = OfStruct::from_item(&parse_quote!(
    struct A(u8, u16);
  ));
  let of_struct = of_struct.unwrap_or_else(|error| panic!("{error}"));
  assert_eq!(tokens(&of_struct.types.all), ["u8", "u16"]);
  let of_enum = OfEnum::from_item(&parse_quote!(
    enum A {
      B,
      C,
    }
  ));
  let of_enum = of_enum.unwrap_or_else(|error| panic!("{error}"));
  assert_eq!((of_enum.variants.len(), of_enum.nothing.len()), (2, 2));

  let wrong = OfStruct::from_item(&parse_quote!(
    enum A {}
  ))
  .map(|_| ());
  assert_eq!(
    wrong.map_err(texts),
    Err(vec![
      "`#[view]` is for a struct, and this is an enum".to_owned()
    ])
  );
}

#[derive(Attrix)]
#[attrix(name = view, on = DeriveInput, no_runtime)]
struct Mix {
  #[attrix(item)]
  params: Params<Param<OfType, OfConst, OfLifetime>>,
  #[attrix(item)]
  names: Params<Ident>,
}

#[derive(Attrix)]
#[attrix(name = view, on = syn::TypeParam)]
struct OfType {
  #[attrix(item)]
  ident: Ident,
  #[attrix(item)]
  bounds: Vec<TypeParamBound>,
  #[attrix(item)]
  default: Option<Type>,
  skip: Flag,
}

#[derive(Attrix)]
#[attrix(name = view, on = syn::ConstParam)]
struct OfConst {
  #[attrix(item)]
  ident: Ident,
  #[attrix(item)]
  ty: Type,
  #[attrix(item)]
  default: Option<Expr>,
  max: Option<u32>,
}

#[derive(Attrix)]
#[attrix(name = view, on = syn::LifetimeParam)]
struct OfLifetime {
  #[attrix(item)]
  lifetime: syn::Lifetime,
  #[attrix(item)]
  bounds: Vec<syn::Lifetime>,
  lent: Flag,
}

#[test]
fn parameters_of_every_kind() {
  let read = |text: &str| Mix::from_item(&parse_str(text).expect("an item"));
  let all = read(
    "struct A<'a, #[view(lent)] 'b: 'a, #[view(skip)] T: Copy + Send = u8, U, \
     #[view(max = 4)] const N: usize = 3, const M: u8> where U: Copy;",
  );
  let all = all.unwrap_or_else(|error| panic!("{error}"));
  assert_eq!(tokens(&all.names.0), ["a", "b", "T", "U", "N", "M"]);
  let mut seen = Vec::new();
  for param in all.params.iter() {
    seen.push(match param {
      Param::Lifetime(one) => format!("{} {} {}", one.lifetime, one.bounds.len(), one.lent.0),
      Param::Type(one) => {
        let default = one.default.is_some();
        format!(
          "{} {} {default} {}",
          one.ident,
          one.bounds.len(),
          one.skip.0
        )
      }
      Param::Const(one) => {
        let default = one.default.is_some();
        let ty = one.ty.to_token_stream();
        format!("{} {ty} {default} {:?}", one.ident, one.max)
      }
    });
  }
  assert_eq!(
    seen,
    [
      "'a 0 false",
      "'b 1 true",
      "T 2 true true",
      "U 0 false false",
      "N usize true Some(4)",
      "M u8 false None"
    ]
  );
  // Each kind alone, and none.
  for (text, len) in [
    ("struct A<'a>;", 1),
    ("struct A<T>;", 1),
    ("struct A<const N: u8>;", 1),
    ("struct A;", 0),
  ] {
    assert_eq!(
      read(text).map(|all| all.params.0.len()).map_err(texts),
      Ok(len)
    );
  }
  let wrong = read("struct A<#[view(skip)] 'a, #[view(lent)] T>;").map(|_| ());
  assert_eq!(wrong.map_err(texts).expect_err("wrong").len(), 2);
}

/// Without a context of its own it reads in that of the `Cx`.
#[derive(Attrix)]
#[attrix(name = view, on = syn::Field, no_runtime)]
struct Anywhere {
  #[attrix(item)]
  at: Place,
  #[attrix(item)]
  near: Span,
  #[attrix(item, with = |field| Ok(field.ident.is_some()))]
  named: bool,
  #[attrix(carry(doc), with = |docs| Ok(docs.len()))]
  docs: usize,
  #[attrix(flatten)]
  words: FieldWords,
}

#[test]
fn one_cx_for_several_items() {
  let field: syn::Field = parse_quote!(#[doc = "a"] #[view(rename = b)] a: u8);
  let mut cx = Cx::new("on_field");
  let first = Anywhere::read_item(&field, &mut cx).expect("right");
  let second = Anywhere::read_item(&field, &mut cx).expect("right");
  assert!(first.named && first.docs == 1);
  assert_eq!((first.at.item(), second.at.item()), (0, 1));
  assert_eq!(cx.places(&second.at, &["rename"]).len(), 1);
  assert!(cx.error().is_none());
  cx.in_context("on_type", |cx| Anywhere::read_item(&field, cx));
  let error = cx.error().expect("it is wrong").to_string();
  assert_eq!(error, "`rename` is for a field");
}

/// The words name two of the parameters, and the item another.
#[derive(Attrix)]
#[attrix(name = view, on = DeriveInput, no_runtime)]
struct Mixed<'a, V, F, W, const N: usize = 2>
where
  V: Take<syn::Variant>,
  F: Take<syn::Field>,
  W: attrix::Value + Clone,
{
  #[attrix(item)]
  body: Body<V, F>,
  word: Option<W>,
  #[attrix(skip)]
  skipped: std::marker::PhantomData<&'a [u8; N]>,
}

#[test]
fn a_struct_with_parameters() {
  let item = parse_quote!(
    #[view(word = 3)]
    struct A {
      a: u8,
    }
  );
  let all = Mixed::<'_, (), Ident2, u8>::from_item(&item).unwrap_or_else(|error| panic!("{error}"));
  assert_eq!(all.word, Some(3));
  assert!(matches!(all.body, Body::Struct(fields) if fields.all[0].0 == "a"));
}

/// The words name `N` in a text alone, and each parameter by way of `Self`.
#[derive(Attrix)]
#[attrix(name = view, on = DeriveInput, no_runtime)]
struct Limited<F: Take<syn::Field>, const N: usize> {
  #[attrix(item)]
  fields: Fields<F>,
  #[attrix(default = "Self::default_limit")]
  limit: usize,
  #[attrix(default = Self::default_limit() + 1)]
  more: usize,
}

impl<F: Take<syn::Field>, const N: usize> Limited<F, N> {
  fn default_limit() -> usize {
    N
  }
}

/// The struct names `W` for its `elsewhere` alone.
#[derive(Attrix)]
#[attrix(name = view, on = syn::Field, no_runtime, elsewhere(Around<W> = "a type"))]
struct Inner<W: attrix::Value> {
  #[attrix(item)]
  ty: Type,
  #[attrix(skip)]
  word: std::marker::PhantomData<fn() -> W>,
}

#[derive(Attrix, Clone)]
struct Around<W: attrix::Value> {
  limit: Option<W>,
}

#[test]
fn parameters_that_the_words_need_in_another_way() {
  let item = parse_quote!(
    struct A {
      a: u8,
    }
  );
  let all = Limited::<Ident2, 7>::from_item(&item).unwrap_or_else(|error| panic!("{error}"));
  assert_eq!((all.limit, all.more, all.fields.len()), (7, 8, 1));
  let field = parse_quote!(#[view(limit = 3)] a: u8);
  let error = Inner::<u8>::from_item(&field).map(|_| ()).map_err(texts);
  assert_eq!(error, Err(vec!["`limit` is for a type".to_owned()]));
}

/// An author's own part.
struct Ident2(Ident);

impl Take<syn::Field> for Ident2 {
  fn take(at: &At<'_, syn::Field>, cx: &mut Cx) -> Option<Self> {
    let name = at.item().ident.clone();
    cx.check(
      name
        .map(Self)
        .ok_or_else(|| syn::Error::new(at.item().name_span(), "it has no name")),
    )
  }
}

#[derive(Attrix)]
#[attrix(name = task, on = syn::ItemFn, no_runtime)]
struct Task {
  #[attrix(item)]
  ident: Ident,
  #[attrix(item)]
  args: Vec<Arg>,
  retries: Option<u32>,
}

#[derive(Attrix)]
#[attrix(name = task, on = syn::PatType)]
struct Arg {
  #[attrix(item)]
  name: Option<Ident>,
  #[attrix(item)]
  ty: Type,
  skip: Flag,
}

#[test]
fn an_attribute_macro() {
  let mut item: syn::ItemFn = parse_quote! {
    #[inline]
    fn run<T>(#[task(skip)] a: u8, #[allow(b)] (b, c): (u8, T)) {}
  };
  let task = Task::from_args(parse_quote!(retries = 3), &item);
  let task = task.unwrap_or_else(|error| panic!("{error}"));
  assert_eq!(
    (task.ident.to_string().as_str(), task.retries),
    ("run", Some(3))
  );
  assert!(task.args[0].skip.0 && task.args[0].name.is_some() && task.args[1].name.is_none());

  let wrong = Task::from_args(parse_quote!(retires = 3), &item).map(|_| ());
  assert_eq!(
    wrong.map_err(texts),
    Err(vec![
      "unknown word `retires` in `#[task(..)]`, did you mean `retries`?".to_owned()
    ])
  );

  Task::take_off(&mut item);
  let there = item.to_token_stream().to_string();
  assert!(!there.contains("task") && there.contains("inline") && there.contains("allow"));
}

#[test]
fn the_group_of_its_words() {
  attrix::check!(Input);
  attrix::check!(Field);
  assert!(attrix::check_fixes::<Input>().is_ok());
}
