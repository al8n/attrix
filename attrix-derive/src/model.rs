//! What the written type says: its words, and the groups beside them.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, quote};
use syn::{
  Attribute, DeriveInput, Field, Fields, Generics, Type, Visibility,
  parse::{Parse, ParseStream},
};

use crate::{
  input::{self, Name, Without},
  own_self,
};

/// What stands on the type itself.
pub struct Container {
  pub ident: Ident,
  pub vis: Visibility,
  pub generics: Generics,
  /// What `Self` is for the author.
  pub own_self: TokenStream,
  pub names: Vec<Name>,
  pub contexts: Vec<(Name, String)>,
  pub elsewhere: Vec<(Type, String)>,
  pub key: Option<Name>,
  pub library: Option<String>,
  pub krate: TokenStream,
}

impl Container {
  pub fn read(input: &DeriveInput) -> syn::Result<Self> {
    let (mut names, mut contexts, mut elsewhere) = (Vec::new(), Vec::new(), Vec::new());
    let (mut key, mut library, mut krate) = (None, None, None);
    each(&input.attrs, |word, input| match word.text.as_str() {
      "name" => input::list(input, &mut names, Name::parse),
      "contexts" => input::list(input, &mut contexts, input::context),
      "elsewhere" => input::list(input, &mut elsewhere, input::other),
      "key" => input::once(&mut key, word, input::value(input, Name::parse)?),
      "of" => input::once(&mut library, word, input::value(input, input::text)?),
      "crate" => input::once(&mut krate, word, input::value(input, input::path)?),
      _ => Err(input::unknown(
        word,
        "`name`, `contexts`, `elsewhere`, `key`, `of`, `crate`",
      )),
    })?;
    Ok(Self {
      ident: input.ident.clone(),
      vis: input.vis.clone(),
      generics: input.generics.clone(),
      own_self: own_self::name(&input.ident, &input.generics),
      names,
      contexts,
      elsewhere,
      key,
      library,
      krate: krate.map_or_else(|| quote!(::attrix), ToTokens::into_token_stream),
    })
  }
}

/// A word.
pub struct Own {
  pub name: Name,
  pub ty: Type,
  pub was: Vec<Name>,
  pub default: Option<Without>,
  pub main: bool,
  pub needs: Vec<(Name, bool)>,
  pub not_with: Vec<Name>,
  pub only: Vec<Name>,
  pub feature: Option<String>,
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

/// The fields of a struct, each list in their order.
pub struct Body {
  pub own: Vec<(Ident, Own)>,
  pub flat: Vec<(Ident, Flat)>,
}

/// The words of `#[attrix(..)]` on a field.
#[derive(Default)]
struct Words {
  name: Option<Name>,
  was: Vec<Name>,
  default: Option<Without>,
  main: Option<()>,
  needs: Vec<(Name, bool)>,
  not_with: Vec<Name>,
  only: Vec<Name>,
  feature: Option<String>,
  flatten: Option<()>,
  context: Option<Name>,
  hide: Vec<Name>,
  rename: Vec<(Name, Name)>,
  fix: Vec<(Name, String)>,
  /// The last one that is for a word alone, and for a group alone.
  for_word: Option<Name>,
  for_group: Option<Name>,
}

impl Words {
  fn read(attrs: &[Attribute]) -> syn::Result<Self> {
    let mut words = Self::default();
    each(attrs, |word, input| words.one(word, input))?;
    let wrong = match words.flatten {
      Some(()) => (
        &words.for_word,
        "is for a word, and not for a group that is flattened",
      ),
      None => (&words.for_group, "is for a group, and needs `flatten`"),
    };
    if let (Some(word), text) = wrong {
      return Err(syn::Error::new(
        word.span,
        format!("`{}` {text}", word.text),
      ));
    }
    Ok(words)
  }

  fn one(&mut self, word: &Name, input: ParseStream<'_>) -> syn::Result<()> {
    let text = word.text.as_str();
    match text {
      "hide" | "rename" | "fix" => self.for_group = Some(word.clone()),
      "flatten" => {}
      _ => self.for_word = Some(word.clone()),
    }
    match text {
      "name" => input::once(&mut self.name, word, input::value(input, Name::parse)?),
      "was" => input::list(input, &mut self.was, Name::parse),
      "default" => input::once(&mut self.default, word, input::default(input)?),
      "main" => input::once(&mut self.main, word, ()),
      "needs" => input::list(input, &mut self.needs, input::needed),
      "not_with" => input::list(input, &mut self.not_with, Name::parse),
      "only" => input::list(input, &mut self.only, Name::parse),
      "feature" => input::once(&mut self.feature, word, input::value(input, input::text)?),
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
        "`name`, `was`, `default`, `main`, `needs`, `not_with`, `only`, `feature`, `flatten`, \
         `hide`, `rename`, `fix`",
      )),
    }
  }

  fn flat(self, name: Name, ty: Type) -> Flat {
    Flat {
      name,
      ty,
      hide: self.hide,
      rename: self.rename,
      fix: self.fix,
      context: self.context,
    }
  }

  fn own(self, name: Name, ty: Type, doc: String) -> Own {
    Own {
      name: self.name.unwrap_or(name),
      ty,
      was: self.was,
      default: self.default,
      main: self.main.is_some(),
      needs: self.needs,
      not_with: self.not_with,
      only: self.only,
      feature: self.feature,
      doc,
    }
  }
}

impl Body {
  /// `of` is the type that they belong to.
  pub fn read(of: &Ident, fields: &Fields) -> syn::Result<Self> {
    let (mut own, mut flat) = (Vec::new(), Vec::new());
    let mut wrong: Option<syn::Error> = None;
    if let Fields::Unnamed(fields) = fields {
      let text = "`Attrix` is for a struct with named fields";
      return Err(syn::Error::new_spanned(fields, text));
    }
    for field in fields {
      match Self::field(of, field) {
        Ok((ident, Ok(word))) => own.push((ident, word)),
        Ok((ident, Err(group))) => flat.push((ident, group)),
        Err(error) => match &mut wrong {
          Some(all) => all.combine(error),
          None => wrong = Some(error),
        },
      }
    }
    if let Some((_, second)) = own.iter().filter(|(_, own)| own.main).nth(1) {
      let text = "two fields are `main`, and `= value` can only set one";
      wrong.get_or_insert(syn::Error::new(second.name.span, text));
    }
    wrong.map_or(Ok(Self { own, flat }), Err)
  }

  fn field(of: &Ident, field: &Field) -> syn::Result<(Ident, Result<Own, Flat>)> {
    let words = Words::read(&field.attrs)?;
    let ident = field.ident.clone().expect("the fields have names");
    let (name, ty) = (Name::of(&ident), field.ty.clone());
    if words.flatten.is_none() {
      return Ok((ident, Ok(words.own(name, ty, doc(&field.attrs)))));
    }
    if is_itself(&ty, of) {
      let text = format!("`{of}` cannot be flattened into itself");
      return Err(syn::Error::new_spanned(ty, text));
    }
    Ok((ident, Err(words.flat(name, ty))))
  }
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
fn doc(attrs: &[Attribute]) -> String {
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
