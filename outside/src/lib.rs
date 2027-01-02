//! Words of every kind that holds syntax, without a feature of `syn` that attrix does not turn on.

use attrix::{
  Attrix, Attrs, Bounds, Docs, Each, Fields, Flag, Func, Given, List, Named, Params, Place,
  Runtime, Typed, Used, WordsOf, syn,
};

/// A struct.
#[derive(Attrix, Clone)]
#[attrix(name = view)]
pub struct View {
  pub skip: Flag,
  pub only: WordsOf<View>,
  pub ty: Option<syn::Type>,
  pub types: List<syn::Type>,
  pub with: Option<Func>,
  pub each: Each<Given<Kind>>,
  pub named: Named<syn::Expr>,
  #[attrix(flatten)]
  pub code: Code,
}

/// Lists of syntax, which have `Debug` and `Eq` all the same.
#[derive(Attrix, Clone, Debug, PartialEq, Eq)]
pub struct Code {
  pub bound: Bounds,
  pub attrs: Attrs,
  pub args: Option<Typed>,
}

/// An enum.
#[derive(Attrix, Clone)]
pub enum Kind {
  One,
  Two { ty: syn::Type },
}

/// A whole item.
#[derive(Attrix, Clone, Debug)]
#[attrix(name = view, on = syn::DeriveInput, runtime = ::demo, shapes(struct))]
pub struct Item {
  #[attrix(item)]
  pub at: Place,
  #[attrix(item)]
  pub docs: Docs,
  #[attrix(item)]
  pub names: Params<syn::Ident>,
  #[attrix(item)]
  pub fields: Fields<Field>,
  pub krate: Runtime,
}

/// A field of it.
#[derive(Attrix, Clone, Debug)]
#[attrix(name = view, on = syn::Field)]
pub struct Field {
  #[attrix(item)]
  pub name: Option<syn::Ident>,
  pub skip: Flag,
}

/// Reads an item from outside the workspace.
pub fn read_item(item: &syn::DeriveInput) -> syn::Result<Item> {
  Item::from_item(item)
}

/// Checks emitted tokens against a runtime path from outside the workspace.
pub fn check_private(krate: &Runtime) -> Vec<String> {
  attrix::test::beside_private(Default::default(), krate.root())
}

/// What a type uses.
pub fn used(generics: &syn::Generics, ty: &syn::Type) -> String {
  format!("{:?}", Used::of(generics, [ty]))
}
