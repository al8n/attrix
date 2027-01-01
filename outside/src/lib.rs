//! Words of every kind that holds syntax, without a feature of `syn` that attrix does not turn on.

use attrix::{Attrix, Attrs, Bounds, Each, Flag, Func, Given, List, Named, Typed, WordsOf, syn};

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
