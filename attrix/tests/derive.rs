//! What the derive offers: ways in, defaults, parameters, contexts of a group.

#![allow(dead_code)]

mod common;

use attrix::{Arg, Attrix, Cx, Flag, Func, List, Switch, Words, syn};
use common::*;
use syn::{Ident, Type, parse_quote};

/// The words of a field.
#[derive(Attrix, Clone, Debug)]
#[attrix(name(fuzz, quickcheck))]
pub struct Four {
  /// Leaves the field out.
  skip: Flag,
  /// The type that is made,
  /// and then converted.
  ///
  /// Not in the table.
  #[attrix(name = type)]
  ty: Option<Type>,
  /// The range.
  range: Option<Arg>,
  /// The function that makes it.
  with: Func,
}

fn item(text: &str) -> syn::ItemStruct {
  syn::parse_str(text).expect("a struct")
}

#[test]
fn from_attributes() {
  let read = |text: &str| {
    let item = item(text);
    Four::from_attributes(item.ident.span(), &item.attrs)
  };
  let four = read("#[fuzz(skip, with = a::b)] #[doc = \"x\"] #[quickcheck(type = u8)] struct S;");
  let four = four.expect("right");
  assert!(four.skip.0 && four.ty.is_some());
  let wrong = read("#[fuzz(skp)] #[quickcheck(with = f, rnge = 3)] struct S;").expect_err("wrong");
  let texts: Vec<_> = wrong.into_iter().map(|error| error.to_string()).collect();
  assert_eq!(
    texts,
    [
      "unknown word `skp` in `#[fuzz(..)]`, did you mean `skip`?",
      "unknown word `rnge` in `#[quickcheck(..)]`, did you mean `range`?",
    ]
  );
  let missing = read("struct S;").expect_err("wrong");
  assert_eq!(missing.to_string(), "`with` is missing in `#[fuzz(..)]`");
  assert_eq!(missing.span().source_text().as_deref(), Some("S"));
}

#[test]
fn the_arguments_of_an_attribute_macro() {
  let four: Four = parse_quote!(with = f, range = 1..=3);
  assert!(four.range.is_some());
  assert!(syn::parse_str::<Four>("with = f, tpe = u8").is_err());
}

#[test]
fn the_table_has_the_docs() {
  assert_eq!(
    Four::TABLE.markdown(),
    "| Word | |\n|---|---|\n| `skip` | Leaves the field out. |\n| `type` | The type that is made, \
     and then converted. |\n| `range` | The range. |\n| `with` | The function that makes it. |\n"
  );
}

const CX: u8 = 7;

// The names of the written code are the author's here, and the expressions do not see the others.
#[derive(Attrix, Clone, Debug)]
struct Defaults {
  #[attrix(default)]
  draft: Option<u8>,
  #[attrix(default = CX + 1)]
  cx: u8,
  #[attrix(default = "make")]
  index: u32,
  #[attrix(default = Func::Expr(parse_quote!(|a, b| a)))]
  word: Func,
  #[attrix(default = List(vec![parse_quote!(a)]))]
  name: List<Ident>,
  #[attrix(default = Arg::Expr(parse_quote!(3)))]
  clone: Arg,
}

fn make() -> u32 {
  40
}

#[test]
fn defaults() {
  let value = read::<Defaults>("").expect("right");
  assert_eq!((value.draft, value.cx, value.index), (None, 8, 40));
  assert_eq!(write(&value).as_deref(), Ok(""));
  let value = read::<Defaults>("cx = 8, index = 3, name(b)").expect("right");
  assert_eq!(value.name.0.len(), 1);
  assert_eq!(write(&value).as_deref(), Ok("index = 3 , name = b"));
}

#[derive(Attrix, Clone, Debug)]
struct Field<X: Words = (), const N: usize = 0> {
  tag: Option<u32>,
  #[attrix(flatten)]
  extra: X,
  inner: Option<Inner<X>>,
}

#[derive(Attrix, Clone, Debug)]
struct Inner<X>
where
  X: Words,
{
  #[attrix(flatten)]
  extra: X,
}

#[derive(Attrix, Clone, Debug)]
struct Extra {
  more: Flag,
}
attrix::check!(Field<Extra>);

#[test]
fn a_group_with_a_parameter() {
  assert!(read::<Field>("tag = 3, inner").is_ok());
  let field = read::<Field<Extra, 3>>("more, inner(more)").expect("right");
  assert!(field.extra.more.0 && field.inner.expect("written").extra.more.0);
  assert!(read::<Field>("more").is_err());
}

// A layer that is read on a type and on a field, at every depth.
#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_type = "a type", on_field = "a field"))]
struct View {
  #[attrix(only(on_type))]
  ctor: Flag,
  #[attrix(only(on_field), was(named))]
  name: Option<Ident>,
  setter: Option<Setter>,
  #[attrix(name = len, only(on_type))]
  all: Option<u8>,
  #[attrix(name = len, only(on_field))]
  one: Switch,
}

#[derive(Attrix, Clone, Debug)]
struct Setter {
  into: Flag,
  #[attrix(only(on_field))]
  name: Option<Ident>,
  #[attrix(only(on_type))]
  ctor: Flag,
}

// And one above it, which has other contexts.
#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(rust = "Rust", schema = "a schema"))]
struct Beside {
  #[attrix(only(rust))]
  ty: Option<Type>,
  #[attrix(flatten(context = on_field), rename(name = called))]
  view: View,
}

#[test]
fn a_group_that_is_read_in_a_context_of_its_own() {
  let read = |context, text: &str| read_in::<Beside>(context, text);
  for context in ["rust", "schema"] {
    let value = read(context, "called = a, len = false, setter(into, name = b)").expect("right");
    assert_eq!(value.view.one, Switch(Some(false)));
    assert_eq!(
      write_in(context, &value).as_deref(),
      Ok("called = a , setter (into , name = b) , len = false")
    );
    assert_eq!(
      read(context, "ctor").expect_err("wrong"),
      ["`ctor` is for a type"]
    );
    assert_eq!(
      read(context, "setter(ctor)").expect_err("wrong"),
      ["`ctor` is for a type"]
    );
    assert_eq!(
      read(context, "named = a").expect_err("wrong"),
      ["`named` is now `called`"]
    );
  }
  assert!(read("rust", "ty = u8, called = a").is_ok());
  assert_eq!(
    read("schema", "ty = u8").expect_err("wrong"),
    ["`ty` is for Rust"]
  );
  // The group by itself.
  assert!(read_in::<View>("on_type", "ctor, len = 3, setter(ctor)").is_ok());
  let mut value = read("rust", "").expect("right");
  value.view.ctor = Flag(true);
  assert_eq!(
    write_in("rust", &value).expect_err("wrong"),
    ["`ctor` is for a type"]
  );
}

#[derive(Attrix, Clone, Debug)]
struct Tagged {
  tag: u8,
  on: Flag,
}
#[derive(Attrix, Clone, Debug)]
struct Seven {
  #[attrix(flatten, fix(tag = 7))]
  tagged: Tagged,
}

#[test]
fn a_group_whose_required_word_is_fixed_may_stand_alone() {
  let seven = value_of::<Seven>("v");
  assert_eq!(seven.expect("right").tagged.tag, 7);
  assert_eq!(
    value_of::<Tagged>("v").expect_err("wrong"),
    ["write `v(tag = ..)`"]
  );
}

fn value_of<V: attrix::Value>(text: &str) -> Result<V, Vec<String>> {
  read::<One<V>>(text).map(|one| one.0)
}

#[derive(Attrix, Clone, Debug)]
struct Long {
  #[attrix(name = type, main)]
  ty: Type,
  max: u8,
}

#[test]
fn a_short_form_that_cannot_be_there() {
  assert!(value_of::<Long>("v(type = U, max = 3)").is_ok());
  assert_eq!(
    value_of::<Long>("v = U").expect_err("wrong"),
    ["write `v(..)`"]
  );
}

#[test]
fn a_reader_written_by_hand() {
  let mut cx = Cx::default();
  let four = Four::read_group("with = f, skip, skip".parse().expect("tokens"), &mut cx);
  assert!(four.is_some());
  assert_eq!(cx.faults()[0].to_string(), "`skip` is given twice");
}

// One word, which is another one in each context, and whose rule belongs to one of them.
#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(a, b))]
struct Shared {
  #[attrix(name = mode, only(a), needs(extra))]
  first: Flag,
  #[attrix(name = mode, only(b))]
  second: Flag,
  #[attrix(default = 3)]
  extra: u8,
}

#[derive(Attrix, Clone, Debug)]
struct SharedInB {
  #[attrix(flatten(context = b), fix(extra = 4))]
  shared: Shared,
}

// In `b` nothing needs the word that is hidden.
#[derive(Attrix, Clone, Debug)]
struct HiddenInB {
  #[attrix(flatten(context = b), hide(extra))]
  shared: Shared,
}

#[test]
fn a_rule_belongs_to_its_field_alone() {
  assert_eq!(
    read_in::<Shared>("a", "mode").expect_err("wrong"),
    ["`mode` needs `extra`"]
  );
  let value = read_in::<Shared>("b", "mode").expect("right");
  assert!(value.second.0 && !value.first.0);
  assert_eq!(write_in("b", &value).as_deref(), Ok("mode"));
  let value = read_in::<Shared>("a", "mode, extra = 3").expect("right");
  assert_eq!(write_in("a", &value).as_deref(), Ok("mode , extra = 3"));
  assert!(read::<SharedInB>("mode").is_ok());
  assert!(read::<HiddenInB>("mode").is_ok());
}

#[derive(Attrix, Clone, Debug)]
struct Node<X: Words = ()> {
  #[attrix(default = Self::LIMIT)]
  limit: u8,
  #[attrix(default = "Self::name")]
  name: u8,
  child: Option<Box<Self>>,
  #[attrix(flatten)]
  extra: X,
}

impl<X: Words> Node<X> {
  const LIMIT: u8 = 9;

  fn name() -> u8 {
    7
  }
}

#[test]
fn self_is_the_type_of_the_author() {
  let node = read::<Node>("child(limit = 3, child)").expect("right");
  let child = node.child.expect("written");
  let last = child.child.expect("written");
  assert_eq!((node.limit, child.limit, last.limit), (9, 3, 9));
  assert_eq!(last.name, 7);
}

mod shared {
  #[derive(attrix::Attrix, Clone, Debug)]
  pub struct Options {
    pub loud: attrix::Flag,
  }
}

#[derive(Attrix, Clone, Debug)]
struct Options {
  #[attrix(flatten)]
  shared: shared::Options,
}

#[test]
fn a_group_of_the_same_name_in_another_module() {
  assert!(read::<Options>("loud").expect("right").shared.loud.0);
}

#[derive(Attrix, Clone, Debug)]
struct Row {
  #[attrix(main)]
  on: Switch,
  #[attrix(flatten)]
  options: shared::Options,
}

#[test]
fn a_word_that_is_a_switch_or_a_group() {
  for (text, short) in [
    ("v", "v"),
    ("v = false", "v = false"),
    ("v(loud)", "v (loud)"),
  ] {
    let row = read::<One<Row>>(text).expect("right");
    assert_eq!(write(&row).as_deref(), Ok(short));
  }
}

#[derive(Attrix, Clone, Debug)]
struct Layer {
  #[attrix(flatten)]
  inside: Inside,
}

#[derive(Attrix, Clone, Debug)]
struct Inside {
  loud: Flag,
  list: Option<Box<Layer>>,
}

#[test]
fn a_group_that_holds_what_it_is_flattened_into() {
  let layer = read::<Layer>("list(list(loud))").expect("right");
  let list = layer.inside.list.expect("written");
  assert!(list.inside.list.expect("written").inside.loud.0);
}

#[derive(Attrix, Clone, Debug)]
struct Boxed {
  skip: Flag,
  #[attrix(flatten, rename(loud = noisy))]
  all: Option<Box<Inside>>,
}

#[test]
fn a_flattened_group_in_a_box() {
  let boxed = read::<Boxed>("skip, noisy").expect("right");
  assert!(boxed.all.as_ref().expect("written").loud.0);
  assert_eq!(write(&boxed).as_deref(), Ok("skip , noisy"));
  assert!(read::<Boxed>("skip").expect("right").all.is_none());
  assert_eq!(faults::<Boxed>("loud"), ["`loud` stands in `list(..)`"]);
}

#[derive(Attrix, Clone, Debug)]
struct Forms {
  #[attrix(no_empty)]
  skip: Option<shared::Options>,
  #[attrix(no_eq)]
  reserved: List<u32>,
  #[attrix(no_eq)]
  row: Option<Row>,
  #[attrix(no_alone, no_empty)]
  more: Option<shared::Options>,
  #[attrix(allow_same)]
  bound: List<Type>,
}

#[test]
fn forms_that_the_author_refuses() {
  for (text, short) in [
    ("skip", "skip"),
    ("skip(loud)", "skip (loud)"),
    ("reserved(3)", "reserved (3)"),
    ("reserved(3, 7)", "reserved (3 , 7)"),
    ("row", "row"),
    ("row(on = false)", "row (on = false)"),
  ] {
    let forms = read::<Forms>(text).expect("right");
    assert_eq!(write(&forms).as_deref(), Ok(short));
  }
  let twice = read::<Forms>("bound = A, bound(B, A)").expect("right");
  assert_eq!(write(&twice).as_deref(), Ok("bound (A , B , A)"));
  assert_eq!(faults::<Forms>("more"), ["write `more(..)`"]);
  assert!(read::<Forms>("more(loud)").is_ok());
  assert_eq!(faults::<Forms>("skip()"), ["`skip()` names nothing"]);
  assert_eq!(faults::<Forms>("reserved = 3"), ["write `reserved(..)`"]);
  assert_eq!(faults::<Forms>("row = false"), ["write `row` or `row(..)`"]);
}

#[derive(Attrix, Clone, Debug)]
struct Now {
  #[attrix(was(option, option_loud = "optional(loud)"))]
  optional: Option<shared::Options>,
  #[attrix(was = default_path)]
  default: Option<Arg>,
}

#[derive(Attrix, Clone, Debug)]
struct Above {
  #[attrix(flatten, rename(optional = maybe))]
  now: Now,
}

#[test]
fn an_earlier_name_of_a_form() {
  assert_eq!(
    faults::<Now>("option, option_loud(x), default_path = a"),
    [
      "`option` is now `optional`",
      "`option_loud` is now `optional(loud)`",
      "`default_path` is now `default`",
    ]
  );
  assert_eq!(
    faults::<Above>("option_loud"),
    ["`option_loud` is now `maybe(loud)`"]
  );
}

#[derive(Attrix, Clone, Debug)]
struct Said {
  #[attrix(no_alone)]
  enabled: Switch,
  #[attrix(no_alone)]
  more: Option<shared::Options>,
}

#[test]
fn a_word_that_cannot_stand_alone_is_written_in_another_form() {
  for (text, short) in [
    ("enabled = true", "enabled = true"),
    ("enabled = false", "enabled = false"),
    ("more()", "more ()"),
  ] {
    let said = read::<Said>(text).expect("right");
    assert_eq!(write(&said).as_deref(), Ok(short));
  }
}

#[derive(Attrix, Clone, Debug)]
struct Quotes {
  #[attrix(default = parse_quote!(Vec<Self>))]
  list: Type,
  #[attrix(default = Some(syn::parse_quote!(Self)))]
  one: Option<Type>,
  #[attrix(default = vec![Self::usual()][0])]
  size: u8,
}

impl Quotes {
  fn usual() -> u8 {
    3
  }
}

#[test]
fn what_is_quoted_keeps_its_self() {
  let quotes = read::<Quotes>("").expect("right");
  assert_eq!(quotes.list, parse_quote!(Vec<Self>));
  assert_eq!(quotes.one, Some(parse_quote!(Self)));
  assert_eq!(quotes.size, 3);
}

#[derive(Attrix, Clone, Debug)]
#[attrix(contexts(on_type = "the struct", on_field = "a field"))]
struct ByContext {
  #[attrix(no_alone(on_type), no_empty(on_type))]
  seq: Option<shared::Options>,
  #[attrix(no_alone = on_type)]
  enabled: Switch,
  #[attrix(no_alone, no_empty)]
  both: Option<shared::Options>,
}

#[derive(Attrix, Clone, Debug)]
struct FlattenedOnType {
  #[attrix(flatten(context = on_type))]
  inner: ByContext,
}

#[derive(Attrix, Clone, Debug)]
struct FlattenedOnField {
  #[attrix(flatten(context = on_field))]
  inner: ByContext,
}

#[test]
fn no_alone_and_no_empty_by_context() {
  // In `on_type`: `seq` alone and `seq()` are refused; `enabled` alone is refused.
  assert_eq!(
    read_in::<ByContext>("on_type", "seq").expect_err("wrong"),
    ["write `seq(..)`"]
  );
  assert_eq!(
    read_in::<ByContext>("on_type", "seq()").expect_err("wrong"),
    ["`seq()` names nothing"]
  );
  assert_eq!(
    read_in::<ByContext>("on_type", "enabled").expect_err("wrong"),
    ["write `enabled = ..`"]
  );
  let on_type = read_in::<ByContext>("on_type", "seq(loud), enabled = true").expect("right");
  assert_eq!(
    write_in("on_type", &on_type).as_deref(),
    Ok("seq (loud) , enabled = true")
  );

  // In `on_field`: `seq` alone, `seq()`, and `enabled` alone are all allowed!
  let on_field = read_in::<ByContext>("on_field", "seq, enabled").expect("right");
  assert!(on_field.seq.is_some() && on_field.enabled == Switch(Some(true)));
  assert_eq!(
    write_in("on_field", &on_field).as_deref(),
    Ok("seq , enabled")
  );
  assert!(read_in::<ByContext>("on_field", "seq()").is_ok());

  // Bare `no_alone` and `no_empty` still hold for every context.
  for context in ["on_type", "on_field"] {
    assert_eq!(
      read_in::<ByContext>(context, "both").expect_err("wrong"),
      ["write `both(..)`"]
    );
    assert_eq!(
      read_in::<ByContext>(context, "both()").expect_err("wrong"),
      ["`both()` names nothing"]
    );
  }

  // Through `flatten(context = ..)`, the group's fixed context decides `no_alone` and `no_empty`.
  assert_eq!(faults::<FlattenedOnType>("seq"), ["write `seq(..)`"]);
  assert_eq!(
    faults::<FlattenedOnType>("seq()"),
    ["`seq()` names nothing"]
  );
  assert!(read::<FlattenedOnField>("seq, enabled").is_ok());
  assert!(read::<FlattenedOnField>("seq()").is_ok());
}

#[derive(Attrix, Clone, Debug)]
struct TryNew {
  name: Option<Ident>,
  error: Type,
}

#[derive(Attrix, Clone, Debug)]
#[attrix(alone = Self { error: syn::parse_quote!(Error) })]
struct AloneOrError {
  error: Type,
}

#[derive(Attrix, Clone, Debug)]
struct Ctors {
  try_new: Option<TryNew>,
  #[attrix(no_alone)]
  checked: Option<AloneOrError>,
}

#[test]
fn a_word_with_a_required_option_and_no_alone_names_that_option() {
  assert_eq!(faults::<Ctors>("try_new"), ["write `try_new(error = ..)`"]);
  assert_eq!(
    faults::<Ctors>("try_new = Err"),
    ["write `try_new(error = ..)`"]
  );
  assert_eq!(faults::<Ctors>("checked"), ["write `checked(error = ..)`"]);
}
