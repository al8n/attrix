//! Which parameters of an item a type uses, and the item's own name.

use std::fmt;

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::{
  GenericArgument, GenericParam, Generics, Ident, Lifetime, PathArguments, Type, WhereClause,
  WherePredicate, ext::IdentExt,
};

/// The parameters of an item that some types use, each in the order of its declaration.
///
/// ```
/// use attrix::{Used, syn};
///
/// let item: syn::ItemStruct = syn::parse_quote! {
///   struct Page<'a, T, U: Iterator, V, const N: usize> {
///     all: &'a [T; N],
///     next: U::Item,
///   }
/// };
/// let used = Used::of(&item.generics, item.fields.iter().map(|field| &field.ty));
/// assert_eq!(used.lifetimes().count(), 1);
/// assert!(used.types().eq(["T", "U"]) && used.constants().eq(["N"]));
/// // `U` stands at the head of `U::Item` alone.
/// assert!(used.as_itself().eq(["T"]));
/// ```
///
/// The names are looked for in the tokens: in paths, arguments, the lengths of arrays, constants in
/// braces, the bounds of `dyn` and `impl`, and `use<..>`. What is called so and is something else is
/// left out: `a::T`, `value.T`, and `T` in `Iterator<T = u8>`. `Self` names no parameter.
#[derive(Clone, Default)]
pub struct Used {
  lifetimes: Vec<Lifetime>,
  /// `true`: it stands somewhere as itself.
  types: Vec<(Ident, bool)>,
  constants: Vec<Ident>,
  has_macro: bool,
}

impl Used {
  /// Those of `generics` that the types use.
  pub fn of<'t>(generics: &Generics, types: impl IntoIterator<Item = &'t Type>) -> Self {
    let mut names = Names::default();
    for ty in types {
      names.find(ty.to_token_stream());
    }
    let mut used = Self {
      has_macro: names.has_macro,
      ..Self::default()
    };
    for param in &generics.params {
      match param {
        GenericParam::Lifetime(param) => {
          if names
            .lifetimes
            .contains(&param.lifetime.ident.unraw().to_string())
          {
            used.lifetimes.push(param.lifetime.clone());
          }
        }
        GenericParam::Type(param) => {
          let name = param.ident.unraw().to_string();
          let mut all = names.idents.iter().filter(|(there, _)| *there == name);
          if let Some((_, first)) = all.next() {
            let as_itself = *first || all.any(|(_, as_itself)| *as_itself);
            used.types.push((param.ident.clone(), as_itself));
          }
        }
        GenericParam::Const(param) => {
          let name = param.ident.unraw().to_string();
          if names.idents.iter().any(|(there, _)| *there == name) {
            used.constants.push(param.ident.clone());
          }
        }
      }
    }
    used
  }

  /// The lifetimes.
  pub fn lifetimes(&self) -> impl Iterator<Item = &Lifetime> {
    self.lifetimes.iter()
  }

  /// The type parameters.
  pub fn types(&self) -> impl Iterator<Item = &Ident> {
    self.types.iter().map(|(ident, _)| ident)
  }

  /// The type parameters that stand as themselves, and not only at the head of a projection, as in
  /// `T::Item` and `<T as Trait>::Out`.
  pub fn as_itself(&self) -> impl Iterator<Item = &Ident> {
    let all = self.types.iter().filter(|(_, as_itself)| *as_itself);
    all.map(|(ident, _)| ident)
  }

  /// The constants.
  pub fn constants(&self) -> impl Iterator<Item = &Ident> {
    self.constants.iter()
  }

  /// Whether no parameter is used.
  pub fn is_empty(&self) -> bool {
    self.lifetimes.is_empty() && self.types.is_empty() && self.constants.is_empty()
  }

  /// `false`: a macro stands in a type, and what it makes cannot be known. The names in its
  /// arguments count as used.
  pub fn is_sure(&self) -> bool {
    !self.has_macro
  }
}

impl fmt::Debug for Used {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let lifetimes = self.lifetimes.iter().map(ToString::to_string);
    let idents = self.types().chain(self.constants());
    f.debug_set()
      .entries(lifetimes.chain(idents.map(ToString::to_string)))
      .finish()
  }
}

/// The names in some tokens, without `r#`.
#[derive(Default)]
struct Names {
  lifetimes: Vec<String>,
  idents: Vec<(String, bool)>,
  has_macro: bool,
}

impl Names {
  fn find(&mut self, tokens: TokenStream) {
    let mut all = Vec::new();
    splice(tokens, &mut all);
    let is = |at: Option<usize>, sign: char| {
      let token = at.and_then(|at| all.get(at));
      matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == sign)
    };
    for (i, token) in all.iter().enumerate() {
      let ident = match token {
        TokenTree::Group(group) => {
          self.has_macro |= is(i.checked_sub(1), '!')
            && matches!(
              i.checked_sub(2).map(|at| &all[at]),
              Some(TokenTree::Ident(_))
            );
          self.find(group.stream());
          continue;
        }
        TokenTree::Ident(ident) => ident.unraw().to_string(),
        _ => continue,
      };
      let (last, before) = (i.checked_sub(1), i.checked_sub(2));
      let (next, after) = (Some(i + 1), Some(i + 2));
      if is(last, '\'') {
        self.lifetimes.push(ident);
        continue;
      }
      let is_path = is(next, ':') && is(after, ':');
      // `a::T`, `a.T`, but not `..T`.
      let is_inner = is(last, ':') && is(before, ':') || is(last, '.') && !is(before, '.');
      // `T = u8`, but neither `T == 1` nor `T => 1`; and `T: Copy`, `T: u8`.
      let is_binding =
        is(next, '=') && !is(after, '=') && !is(after, '>') || is(next, ':') && !is_path;
      if is_inner || is_binding {
        continue;
      }
      let is_cast = matches!(all.get(i + 1), Some(TokenTree::Ident(next)) if next == "as");
      self
        .idents
        .push((ident, !(is_path || is(last, '<') && is_cast)));
    }
  }
}

/// The tokens, with what stands in a group without delimiters in the place of the group.
fn splice(tokens: TokenStream, all: &mut Vec<TokenTree>) {
  for token in tokens {
    match token {
      TokenTree::Group(group) if group.delimiter() == Delimiter::None => {
        splice(group.stream(), all);
      }
      token => all.push(token),
    }
  }
}

/// Whether a type is the item itself: `Self`, or the item's name with its own parameters in their
/// order.
///
/// ```
/// use attrix::{is_item, syn};
///
/// let item: syn::ItemStruct = syn::parse_quote!(struct Tree<T, const N: usize>;);
/// let is_it = |ty: syn::Type| is_item(&ty, &item.ident, &item.generics);
/// assert!(is_it(syn::parse_quote!(Self)) && is_it(syn::parse_quote!(Tree<T, N>)));
/// assert!(!is_it(syn::parse_quote!(Tree<u8, N>)));
/// ```
pub fn is_item(ty: &Type, ident: &Ident, generics: &Generics) -> bool {
  let path = match ty {
    Type::Group(ty) => return is_item(&ty.elem, ident, generics),
    Type::Paren(ty) => return is_item(&ty.elem, ident, generics),
    Type::Path(ty) if ty.qself.is_none() && ty.path.segments.len() == 1 => &ty.path.segments[0],
    _ => return false,
  };
  let args: Vec<String> = match &path.arguments {
    PathArguments::None => Vec::new(),
    PathArguments::AngleBracketed(args) => args.args.iter().map(argument).collect(),
    _ => return false,
  };
  if path.ident == "Self" {
    return args.is_empty();
  }
  let own = generics.params.iter().map(|param| match param {
    GenericParam::Lifetime(param) => format!("'{}", param.lifetime.ident.unraw()),
    GenericParam::Type(param) => param.ident.unraw().to_string(),
    GenericParam::Const(param) => param.ident.unraw().to_string(),
  });
  path.ident.unraw() == ident.unraw() && own.eq(args)
}

/// An argument that may be the name of a parameter. `{ N }` is `N`, and `(T)` is `T`.
fn argument(arg: &GenericArgument) -> String {
  let mut tokens = Vec::new();
  splice(arg.to_token_stream(), &mut tokens);
  if let [TokenTree::Group(group)] = &tokens[..] {
    if group.delimiter() != Delimiter::Bracket {
      tokens = group.stream().into_iter().collect();
    }
  }
  let text = tokens.iter().map(|token| match token {
    TokenTree::Ident(ident) => ident.unraw().to_string(),
    token => token.to_string(),
  });
  text.collect()
}

/// The tokens with the item's own name for each `Self`, for code that stands outside of the item's
/// impls, where `Self` is another type.
///
/// ```
/// use attrix::{name_self, syn};
///
/// let item: syn::ItemStruct = syn::parse_quote!(struct Tree<T>;);
/// let ty = name_self(syn::parse_quote!(Option<Box<Self>>), &item.ident, &item.generics);
/// let ty: syn::Type = syn::parse2(ty)?;
/// assert_eq!(ty, syn::parse_quote!(Option<Box<Tree::<T>>>));
/// # Ok::<(), syn::Error>(())
/// ```
pub fn name_self(tokens: TokenStream, ident: &Ident, generics: &Generics) -> TokenStream {
  let (_, args, _) = generics.split_for_impl();
  let args = args.as_turbofish();
  put_name(tokens, &quote!(#ident #args))
}

fn put_name(tokens: TokenStream, name: &TokenStream) -> TokenStream {
  let one = |token| match token {
    TokenTree::Ident(there) if there == "Self" => {
      let name = name.clone().into_iter().map(|mut token| {
        token.set_span(there.span());
        token
      });
      name.collect()
    }
    TokenTree::Group(group) => {
      let mut new = Group::new(group.delimiter(), put_name(group.stream(), name));
      new.set_span(group.span());
      TokenTree::from(new).into()
    }
    token => TokenStream::from(token),
  };
  tokens.into_iter().flat_map(one).collect()
}

/// The `where` clause of an item with more predicates, none of them twice. `None`: there are none.
///
/// ```
/// use attrix::{syn, where_clause};
///
/// let item: syn::ItemStruct = syn::parse_quote!(struct Tree<T> where T: Copy;);
/// let more = [syn::parse_quote!(T: Copy), syn::parse_quote!(T: Send)];
/// assert_eq!(where_clause(&item.generics, more).unwrap().predicates.len(), 2);
/// ```
pub fn where_clause(
  generics: &Generics,
  more: impl IntoIterator<Item = WherePredicate>,
) -> Option<WhereClause> {
  let mut clause = generics
    .where_clause
    .clone()
    .unwrap_or_else(|| WhereClause {
      where_token: Default::default(),
      predicates: Default::default(),
    });
  let text = |one: &WherePredicate| one.to_token_stream().to_string();
  let mut there: Vec<_> = clause.predicates.iter().map(text).collect();
  for one in more {
    let text = text(&one);
    if !there.contains(&text) {
      there.push(text);
      clause.predicates.push(one);
    }
  }
  (!clause.predicates.is_empty()).then_some(clause)
}
