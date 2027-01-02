//! What the written type says: its words, and the groups beside them.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, quote};
use syn::{
  Attribute, Data, DeriveInput, Field, Fields, Generics, LitStr, Type, Visibility,
  parse::{Parse, ParseStream},
  parse_quote,
};

use crate::{
  case::Case,
  input::{self, Map, Name, Rule, Without},
  own_self,
  shapes::{self, Shapes},
};

/// What stands on the type itself.
pub struct Container {
  pub ident: Ident,
  /// Of a struct that is written beside the author's: what a text calls it.
  pub written_as: Option<String>,
  pub vis: Visibility,
  pub generics: Generics,
  /// What `Self` is for the author.
  pub own_self: TokenStream,
  pub names: Vec<Name>,
  pub contexts: Vec<(Name, String)>,
  pub elsewhere: Vec<(Type, String)>,
  pub key: Option<Name>,
  pub rename_all: Option<Case>,
  /// What the words have that are not written, as a value of the type.
  pub default: Option<Without>,
  /// What the word alone means.
  pub alone: Option<Without>,
  /// Reads `word = ..`.
  pub eq: Option<TokenStream>,
  pub library: Option<String>,
  pub krate: TokenStream,
  /// The item that is read into the struct.
  pub on: Option<Type>,
  /// The context that its words are read in.
  pub context: Option<Name>,
  pub shapes: Option<Shapes>,
  /// The default path of the macro's runtime crate.
  pub runtime: Option<(String, Span)>,
  /// The reader explicitly writes no code of a runtime crate.
  pub no_runtime: bool,
}

impl Container {
  pub fn read(input: &DeriveInput) -> syn::Result<Self> {
    let (mut names, mut contexts, mut elsewhere) = (Vec::new(), Vec::new(), Vec::new());
    let (mut key, mut library, mut krate) = (None, None, None);
    let (mut rename_all, mut default, mut alone, mut eq) = (None, None, None, None);
    let (mut on, mut context, mut shapes) = (None, None, None);
    let (mut runtime, mut no_runtime) = (None, None);
    let mut seen = Vec::new();
    let data = &input.data;
    each(&input.attrs, |word, input| {
      seen.push(word.clone());
      match word.text.as_str() {
        "name" => input::list(input, &mut names, Name::parse),
        "contexts" => input::list(input, &mut contexts, input::context),
        "elsewhere" => input::list(input, &mut elsewhere, input::other),
        "key" => input::once(&mut key, word, input::value(input, Name::parse)?),
        "rename_all" => input::once(&mut rename_all, word, input::value(input, Case::parse)?),
        "default" if matches!(data, Data::Enum(_)) => {
          let text = "`default` of an enum stands on one of its variants";
          Err(syn::Error::new(word.span, text))
        }
        "default" => input::once(&mut default, word, input::default(input)?),
        "alone" => input::once(&mut alone, word, input::given(input)?),
        "eq" => input::once(&mut eq, word, input::value(input, input::function)?),
        "of" => input::once(&mut library, word, input::value(input, input::text)?),
        "crate" => input::once(&mut krate, word, input::value(input, input::path)?),
        "on" => input::once(&mut on, word, input::value(input, input::ty)?),
        "context" => input::once(&mut context, word, input::value(input, Name::parse)?),
        "shapes" => input::once(&mut shapes, word, shapes::read(input)?),
        "runtime" => input::once(
          &mut runtime,
          word,
          (input::value(input, input::runtime_path)?, word.span),
        ),
        "no_runtime" => input::once(&mut no_runtime, word, word.span),
        _ => Err(input::unknown(
          word,
          "`name`, `contexts`, `elsewhere`, `key`, `rename_all`, `default`, `alone`, `eq`, `of`, `crate`, \
         `on`, `context`, `shapes`, `runtime`, `no_runtime`",
        )),
      }
    })?;
    let (others, text): (&[&str], _) = match on {
      Some(_) => (
        &["key", "default", "alone", "eq"],
        "is for a group of words, and not for a struct that an item is read into",
      ),
      None => (
        &["context", "shapes", "runtime", "no_runtime"],
        "needs `on = ..`, the item that is read",
      ),
    };
    if let Some(word) = seen.iter().find(|word| others.contains(&&*word.text)) {
      return Err(syn::Error::new(
        word.span,
        format!("`{}` {text}", word.text),
      ));
    }
    if let (Some(_), Some(no_span)) = (&runtime, no_runtime) {
      return Err(syn::Error::new(
        no_span,
        "`no_runtime` cannot stand beside `runtime`",
      ));
    }
    Ok(Self {
      ident: input.ident.clone(),
      written_as: None,
      vis: input.vis.clone(),
      generics: input.generics.clone(),
      own_self: own_self::name(&input.ident, &input.generics),
      names,
      contexts,
      elsewhere,
      key,
      rename_all,
      default,
      alone,
      eq,
      library,
      krate: krate.map_or_else(|| quote!(::attrix), ToTokens::into_token_stream),
      on,
      context,
      shapes,
      runtime,
      no_runtime: no_runtime.is_some(),
    })
  }
}

impl Container {
  /// Of the struct that is written for the fields of a variant.
  pub fn variant(&self, ident: &Ident) -> Self {
    Self {
      ident: Ident::new(&format!("__AttrixVariant{ident}"), mixed(ident.span())),
      written_as: Some(format!("{}::{ident}", self.ident)),
      vis: Visibility::Inherited,
      generics: self.generics.clone(),
      own_self: self.own_self.clone(),
      names: Vec::new(),
      contexts: Vec::new(),
      elsewhere: Vec::new(),
      key: None,
      rename_all: None,
      default: None,
      alone: None,
      eq: None,
      library: self
        .library
        .clone()
        .or(self.names.first().map(|name| name.text.clone())),
      krate: self.krate.clone(),
      on: None,
      context: None,
      shapes: None,
      runtime: None,
      no_runtime: false,
    }
  }
}

/// A word.
pub struct Own {
  pub name: Name,
  /// The type that is read.
  pub ty: Type,
  /// What makes the field of it, whose type is another one.
  pub map: Option<(Type, Map)>,
  /// Each with what stands behind the word now.
  pub was: Vec<(Name, String)>,
  pub default: Option<Without>,
  pub main: bool,
  pub rules: Vec<Rule>,
  pub only: Vec<Name>,
  pub feature: Option<String>,
  pub no_eq: bool,
  pub no_alone: Option<Vec<Name>>,
  pub no_empty: Option<Vec<Name>>,
  pub allow_same: bool,
  pub join: bool,
  pub doc: String,
}

/// A group whose words stand beside the others.
pub struct Flat {
  pub name: Name,
  pub ty: Type,
  pub hide: Vec<Name>,
  pub rename: Vec<(Name, Name)>,
  pub fix: Vec<(Name, String)>,
  pub context: Option<Name>,
}

/// A field that no word fills.
pub struct Skipped {
  pub ty: Type,
  pub default: Option<Without>,
}

/// The field that takes the words which no table knows.
pub struct Rest {
  pub ident: Ident,
  pub name: Name,
  pub ty: Type,
  pub allow_same: bool,
}

/// The fields of a struct, each list in their order.
pub struct Body {
  pub skipped: Vec<(Ident, Skipped)>,
  pub own: Vec<(Ident, Own)>,
  pub flat: Vec<(Ident, Flat)>,
  pub rest: Option<Rest>,
}

/// The words of `#[attrix(..)]` on a field.
#[derive(Default)]
pub struct Words {
  name: Option<Name>,
  was: Vec<(Name, Option<LitStr>)>,
  default: Option<Without>,
  main: Option<()>,
  rules: Vec<Rule>,
  only: Vec<Name>,
  feature: Option<String>,
  no_eq: Option<()>,
  no_alone: Option<Vec<Name>>,
  no_empty: Option<Vec<Name>>,
  allow_same: Option<()>,
  join: Option<()>,
  skip: Option<()>,
  rest: Option<()>,
  map: Option<Map>,
  flatten: Option<()>,
  item: Option<()>,
  /// The names of the attributes. Without any, the rest.
  carry: Option<Vec<Name>>,
  context: Option<Name>,
  hide: Vec<Name>,
  rename: Vec<(Name, Name)>,
  fix: Vec<(Name, String)>,
  /// All that are written, in their order.
  seen: Vec<Name>,
}

impl Words {
  pub fn read(attrs: &[Attribute]) -> syn::Result<Self> {
    let mut words = Self::default();
    each(attrs, |word, input| words.one(word, input))?;
    if words.item.is_some() || words.carry.is_some() {
      words.only_part()?;
      return Ok(words);
    }
    let of_group = ["flatten", "hide", "rename", "fix"];
    let (word, text) = match words.flatten {
      Some(()) => (
        words
          .seen
          .iter()
          .find(|word| !of_group.contains(&&*word.text)),
        "is for a word, and not for a group that is flattened",
      ),
      None => (words.seen(&of_group), "is for a group, and needs `flatten`"),
    };
    if let Some(word) = word {
      return Err(syn::Error::new(
        word.span,
        format!("`{}` {text}", word.text),
      ));
    }
    if words.skip.is_some() {
      let mut other = words.seen.iter();
      if let Some(word) = other.find(|word| !matches!(&*word.text, "skip" | "default")) {
        let text = format!("`{}` is for a word, and `skip` leaves none", word.text);
        return Err(syn::Error::new(word.span, text));
      }
    }
    if words.rest.is_some() {
      let mut other = words.seen.iter();
      if let Some(word) = other.find(|word| !matches!(&*word.text, "rest" | "allow_same")) {
        let text = format!("`{}` is for a word, and `rest` takes many", word.text);
        return Err(syn::Error::new(word.span, text));
      }
    }
    Ok(words)
  }

  /// Refuses what a part of an item does not take.
  fn only_part(&self) -> syn::Result<()> {
    if let (Some(()), Some(_)) = (self.item, &self.carry) {
      let word = self.seen(&["carry"]).expect("it is written");
      let text = "a field holds a part of the item or attributes of it, and not both";
      return Err(syn::Error::new(word.span, text));
    }
    let mut seen = self.seen.iter();
    if let Some(word) = seen.find(|word| !matches!(&*word.text, "item" | "carry" | "with")) {
      let text = format!(
        "`{}` is for a word, and no word fills this field",
        word.text
      );
      return Err(syn::Error::new(word.span, text));
    }
    if self.map.as_ref().is_some_and(|map| map.write.is_some()) {
      let word = self.seen(&["with"]).expect("it is written");
      let text = "`write` is for a word: an item is not written back";
      return Err(syn::Error::new(word.span, text));
    }
    Ok(())
  }

  /// Of a field that the item fills: the attributes that it takes, and the function that makes it.
  pub fn part(self) -> Option<(Option<Vec<Name>>, Option<Map>)> {
    (self.item.is_some() || self.carry.is_some()).then_some((self.carry, self.map))
  }

  /// The first of these that is written.
  pub fn seen(&self, names: &[&str]) -> Option<&Name> {
    self.seen.iter().find(|word| names.contains(&&*word.text))
  }

  fn one(&mut self, word: &Name, input: ParseStream<'_>) -> syn::Result<()> {
    self.seen.push(word.clone());
    match word.text.as_str() {
      "name" => input::once(&mut self.name, word, input::value(input, Name::parse)?),
      "was" => input::list(input, &mut self.was, input::earlier),
      "default" => input::once(&mut self.default, word, input::default(input)?),
      "main" => input::once(&mut self.main, word, ()),
      "needs" | "needs_one_of" | "not_with" => {
        self.rules.push(input::rule(word, input)?);
        Ok(())
      }
      "only" => input::list(input, &mut self.only, Name::parse),
      "feature" => input::once(&mut self.feature, word, input::value(input, input::text)?),
      "no_eq" => input::once(&mut self.no_eq, word, ()),
      "no_alone" => {
        let mut contexts = Vec::new();
        if input::is_open(input) || input.peek(syn::Token![=]) {
          input::list(input, &mut contexts, Name::parse)?;
        }
        input::once(&mut self.no_alone, word, contexts)
      }
      "allow_same" => input::once(&mut self.allow_same, word, ()),
      "no_empty" => {
        let mut contexts = Vec::new();
        if input::is_open(input) || input.peek(syn::Token![=]) {
          input::list(input, &mut contexts, Name::parse)?;
        }
        input::once(&mut self.no_empty, word, contexts)
      }
      "join" => input::once(&mut self.join, word, ()),
      "skip" => input::once(&mut self.skip, word, ()),
      "rest" => input::once(&mut self.rest, word, ()),
      "item" => input::once(&mut self.item, word, ()),
      "carry" => {
        let mut names = Vec::new();
        if input::is_open(input) || input.peek(syn::Token![=]) {
          input::list(input, &mut names, input::attribute)?;
        }
        input::once(&mut self.carry, word, names)
      }
      "map" | "try_map" | "with" => {
        let map = input::map(word, input)?;
        if self.map.is_some() {
          let text = "one of `map`, `try_map` and `with` makes the value";
          return Err(syn::Error::new(word.span, text));
        }
        self.map = Some(map);
        Ok(())
      }
      "flatten" => {
        input::once(&mut self.flatten, word, ())?;
        if !input::is_open(input) {
          return Ok(());
        }
        let content;
        syn::parenthesized!(content in input);
        input::entries(&content, |word, input| match word.text.as_str() {
          "context" => input::once(&mut self.context, word, input::value(input, Name::parse)?),
          _ => Err(input::unknown(word, "`context`")),
        })
      }
      "hide" => input::list(input, &mut self.hide, Name::parse),
      "rename" => input::list(input, &mut self.rename, input::renamed),
      "fix" => input::list(input, &mut self.fix, input::fixed),
      _ => Err(input::unknown(
        word,
        "`name`, `was`, `default`, `main`, `needs`, `needs_one_of`, `not_with`, `only`, `feature`, `no_eq`, \
         `no_alone`, `no_empty`, `join`, `allow_same`, `skip`, `rest`, `map`, `try_map`, `with`, \
         `flatten`, `hide`, `rename`, `fix`, `item`, `carry`",
      )),
    }
  }

  /// Of the value of a variant, which has no name and takes none.
  pub fn none(attrs: &[Attribute]) -> syn::Result<()> {
    each(attrs, |word, _| {
      let text = format!(
        "`{}` stands on the variant, and not on its value",
        word.text
      );
      Err(syn::Error::new(word.span, text))
    })
  }

  /// Of a variant, which takes fewer words.
  pub fn of_variant(attrs: &[Attribute], fields: &Fields) -> syn::Result<Self> {
    let words = Self::read(attrs)?.of_group()?;
    let refuse = |names: &[&str], text: &str| match words.seen(names) {
      Some(word) => Err(syn::Error::new(word.span, text)),
      None => Ok(()),
    };
    refuse(
      &["main", "join", "needs", "needs_one_of", "not_with"],
      "`main`, `join` and the rules are for a field: one variant stands alone",
    )?;
    refuse(
      &["rest"],
      "`rest` is for a field of a struct: a variant is known by its word",
    )?;
    if !matches!(fields, Fields::Unnamed(_)) {
      refuse(
        &["flatten"],
        "`flatten` is for a variant that holds a group",
      )?;
    }
    if !matches!(fields, Fields::Unnamed(_)) {
      refuse(
        &["map", "try_map", "with"],
        "a function makes the value of a variant, and this one has none",
      )?;
    }
    if !matches!((&words.default, fields), (Some(Without::Own), Fields::Unit)) {
      refuse(
        &["default"],
        "`default` is for a variant without a value, and has none itself",
      )?;
    }
    Ok(words)
  }

  /// The same in a struct that no item is read into.
  fn of_group(self) -> syn::Result<Self> {
    match self.seen(&["item", "carry"]) {
      Some(word) => {
        let text = format!("`{}` needs `#[attrix(on = ..)]` on the struct", word.text);
        Err(syn::Error::new(word.span, text))
      }
      None => Ok(self),
    }
  }

  pub fn is_flat(&self) -> bool {
    self.flatten.is_some()
  }

  pub fn is_skipped(&self) -> bool {
    self.skip.is_some()
  }

  pub fn is_word(&self) -> bool {
    self.flatten.is_none()
      && self.skip.is_none()
      && self.rest.is_none()
      && self.map.is_none()
      && self.item.is_none()
      && self.carry.is_none()
  }

  pub fn is_default(&self) -> bool {
    self.default.is_some()
  }

  /// `of` is the type that the group is flattened into.
  pub fn flat(self, of: &Ident, name: Name, ty: Type) -> syn::Result<Flat> {
    if is_itself(&ty, of) {
      let text = format!("`{of}` cannot be flattened into itself");
      return Err(syn::Error::new_spanned(ty, text));
    }
    Ok(self.into_flat(name, ty))
  }

  fn into_flat(self, name: Name, ty: Type) -> Flat {
    Flat {
      name,
      ty,
      hide: self.hide,
      rename: self.rename,
      fix: self.fix,
      context: self.context,
    }
  }

  pub fn own(self, of: &Container, name: Name, ty: Type, doc: String) -> syn::Result<Own> {
    let name = match (self.name, &of.runtime, self.map.is_none()) {
      (Some(explicit), Some(_), true)
        if runtime_shape(&ty).is_some() && explicit.text != "crate" =>
      {
        return Err(syn::Error::new(
          explicit.span,
          "a `Runtime` field takes the word `crate`",
        ));
      }
      (Some(explicit), _, _) => explicit,
      (None, Some(_), true) if runtime_shape(&ty).is_some() => Name {
        text: "crate".to_owned(),
        span: name.span,
      },
      (None, _, _) => name,
    };
    let mut default = self.default;
    if default.is_none() && self.map.is_none() {
      if let (Some((path, _)), Some(shape)) = (&of.runtime, runtime_shape(&ty)) {
        let (krate, p) = (&of.krate, of.hidden());
        match shape {
          RuntimeShape::Plain => {
            default = Some(Without::Value(quote!(#p::runtime(#path))));
          }
          RuntimeShape::Given => {
            default = Some(Without::Value(
              quote!(#krate::Given::from(#p::runtime(#path))),
            ));
          }
          RuntimeShape::Optional => {}
        }
      }
    }
    let (ty, map) = match self.map {
      Some(map) => {
        let p = of.hidden();
        let from = map.from.clone();
        let from = from.unwrap_or_else(|| parse_quote!(#p::With<#ty>));
        (from, Some((ty, map)))
      }
      None => (ty, None),
    };
    let was = self.was.into_iter().map(|(old, now)| {
      let rest = now.map(|now| behind(&name.text, &now)).transpose()?;
      Ok((old, rest.unwrap_or_default()))
    });
    Ok(Own {
      was: collect(was)?,
      name,
      ty,
      map,
      default,
      main: self.main.is_some(),
      rules: self.rules,
      only: self.only,
      feature: self.feature,
      no_eq: self.no_eq.is_some(),
      no_alone: self.no_alone,
      no_empty: self.no_empty,
      allow_same: self.allow_same.is_some(),
      join: self.join.is_some(),
      doc,
    })
  }
}

/// What stands behind the word in `word(..)`. The user of a layer may have another name for it.
fn behind(word: &str, form: &LitStr) -> syn::Result<String> {
  let text = form.value();
  match text.strip_prefix(word) {
    Some(rest) if rest.trim_start().starts_with(['(', '=']) => Ok(rest.to_owned()),
    _ => {
      let text = format!("this is a form of the word itself, such as `{word}(..)`");
      Err(syn::Error::new(form.span(), text))
    }
  }
}

enum One {
  Own(Box<Own>),
  Flat(Flat),
  Skipped(Skipped),
  Rest(Rest),
}

impl Body {
  /// `ident` is the type that they belong to.
  pub fn read(of: &Container, ident: &Ident, fields: &Fields) -> syn::Result<Self> {
    let (mut own, mut flat, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    let mut rest = None;
    if let Fields::Unnamed(fields) = fields {
      let text = "`Attrix` is for a struct with named fields";
      return Err(syn::Error::new_spanned(fields, text));
    }
    for (ident, field) in collect(fields.iter().map(|field| Self::field(of, ident, field)))? {
      match field {
        One::Own(word) => own.push((ident, *word)),
        One::Flat(group) => flat.push((ident, group)),
        One::Skipped(field) => skipped.push((ident, field)),
        One::Rest(second) if rest.is_some() => {
          let text = "two fields are `rest`, and a word can only go to one";
          return Err(syn::Error::new(second.name.span, text));
        }
        One::Rest(field) => rest = Some(field),
      }
    }
    let mut main = own.iter().filter(|(_, own): &&(_, Own)| own.main);
    if let (Some(_), Some((_, second))) = (main.next(), main.next()) {
      let text = "two fields are `main`, and `= value` can only set one";
      return Err(syn::Error::new(second.name.span, text));
    }
    if let (Some(_), Some((_, main))) = (&of.eq, own.iter().find(|(_, own)| own.main)) {
      let text = "`= value` is read by the function of `eq`, and sets no field";
      return Err(syn::Error::new(main.name.span, text));
    }
    Ok(Self {
      skipped,
      own,
      flat,
      rest,
    })
  }

  fn field(of: &Container, itself: &Ident, field: &Field) -> syn::Result<(Ident, One)> {
    let words = Words::read(&field.attrs)?.of_group()?;
    let ident = field.ident.clone().expect("the fields have names");
    let (mut name, ty) = (Name::of(&ident), field.ty.clone());
    if let Some(case) = of.rename_all {
      name.text = case.of_field(&name.text);
    }
    let one = if words.is_skipped() {
      let default = words.default;
      One::Skipped(Skipped { ty, default })
    } else if words.rest.is_some() {
      let (ident, allow_same) = (ident.clone(), words.allow_same.is_some());
      One::Rest(Rest {
        ident,
        name,
        ty,
        allow_same,
      })
    } else if words.is_flat() {
      One::Flat(words.flat(itself, name, ty)?)
    } else {
      One::Own(Box::new(words.own(of, name, ty, doc(&field.attrs))?))
    };
    Ok((ident, one))
  }
}

/// All of them, or all errors.
pub fn collect<T>(all: impl Iterator<Item = syn::Result<T>>) -> syn::Result<Vec<T>> {
  let (mut right, mut wrong) = (Vec::new(), None::<syn::Error>);
  for one in all {
    match (one, &mut wrong) {
      (Ok(one), _) => right.push(one),
      (Err(error), Some(all)) => all.combine(error),
      (Err(error), None) => wrong = Some(error),
    }
  }
  wrong.map_or(Ok(right), Err)
}

/// Whether the type is `ident` itself, and not one in another module or around it.
fn is_itself(ty: &Type, ident: &Ident) -> bool {
  matches!(ty, Type::Path(ty) if ty.qself.is_none()
    && ty.path.leading_colon.is_none()
    && ty.path.segments.len() == 1
    && ty.path.segments[0].ident == *ident)
}

/// Reads the words of every `#[attrix(..)]`.
fn each(
  attrs: &[Attribute],
  mut one: impl FnMut(&Name, ParseStream<'_>) -> syn::Result<()>,
) -> syn::Result<()> {
  for attr in attrs.iter().filter(|attr| attr.path().is_ident("attrix")) {
    attr.parse_args_with(|input: ParseStream<'_>| input::entries(input, &mut one))?;
  }
  Ok(())
}

/// The first paragraph of the `///`, in one line.
pub fn doc(attrs: &[Attribute]) -> String {
  let lines = attrs.iter().filter_map(|attr| match &attr.meta {
    syn::Meta::NameValue(meta) if meta.path.is_ident("doc") => match &meta.value {
      syn::Expr::Lit(syn::ExprLit {
        lit: syn::Lit::Str(lit),
        ..
      }) => Some(lit.value()),
      _ => None,
    },
    _ => None,
  });
  let all: Vec<String> = lines
    .collect::<Vec<_>>()
    .join("\n")
    .lines()
    .map(|line| line.trim().to_owned())
    .collect();
  let first = all
    .iter()
    .skip_while(|line| line.is_empty())
    .take_while(|line| !line.is_empty());
  first.cloned().collect::<Vec<_>>().join(" ")
}

/// A span that hides the names of the written code from what the author wrote.
pub fn mixed(span: Span) -> Span {
  span.resolved_at(Span::mixed_site())
}

/// How a field holds a [`Runtime`](attrix::Runtime) path.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuntimeShape {
  /// `Runtime`
  Plain,
  /// `Given<Runtime>`
  Given,
  /// `Option<Runtime>`, `Option<Given<Runtime>>`, or `Given<Option<Runtime>>`
  Optional,
}

/// Recognizes a field type that holds `Runtime` (directly, in `Given`, or in `Option`).
pub fn runtime_shape(ty: &Type) -> Option<RuntimeShape> {
  match ty {
    Type::Group(group) => runtime_shape(&group.elem),
    Type::Path(path) if path.qself.is_none() => {
      let last = path.path.segments.last()?;
      let name = last.ident.to_string();
      match (name.as_str(), &last.arguments) {
        ("Runtime", syn::PathArguments::None) => Some(RuntimeShape::Plain),
        ("Option", syn::PathArguments::AngleBracketed(args)) if args.args.len() == 1 => {
          let syn::GenericArgument::Type(inner) = &args.args[0] else {
            return None;
          };
          runtime_shape(inner).map(|_| RuntimeShape::Optional)
        }
        ("Given", syn::PathArguments::AngleBracketed(args)) if args.args.len() == 1 => {
          let syn::GenericArgument::Type(inner) = &args.args[0] else {
            return None;
          };
          match runtime_shape(inner)? {
            RuntimeShape::Plain | RuntimeShape::Given => Some(RuntimeShape::Given),
            RuntimeShape::Optional => Some(RuntimeShape::Optional),
          }
        }
        _ => None,
      }
    }
    _ => None,
  }
}
