//! Values and functions, which are paths in quotes and expressions without.

use std::fmt;

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Expr, ExprLit, ExprPath, Lit, LitStr, parse::ParseStream};

use crate::{kind, kinds::text::whole};

/// A value: `"path::to::f"`, which is called, or an expression.
///
/// As tokens it is the code that gives the value. That may be any expression, so bind it before
/// anything is done with it.
#[derive(Clone)]
pub enum Arg {
  /// A path in quotes.
  Path(ExprPath),
  /// An expression.
  Expr(Expr),
}

impl Arg {
  fn read(input: ParseStream<'_>) -> syn::Result<Self> {
    // `"a".to_string()` begins with a literal and is an expression, so all of it is read first.
    let lit = match input.parse()? {
      Expr::Lit(ExprLit {
        attrs,
        lit: Lit::Str(lit),
      }) if attrs.is_empty() => lit,
      expr => return Ok(Self::Expr(expr)),
    };
    let path = whole(lit.clone())?.parse();
    path.map(Self::Path).map_err(|_| {
      let text = "a quoted value is a path; for text, write an expression such as \
                  `String::from(\"..\")`";
      syn::Error::new(lit.span(), text)
    })
  }

  fn written(&self) -> TokenStream {
    match self {
      Self::Path(path) => quoted(path),
      Self::Expr(expr) => expr.to_token_stream(),
    }
  }
}

fn quoted(path: &ExprPath) -> TokenStream {
  let span = syn::spanned::Spanned::span(path);
  LitStr::new(&path.to_token_stream().to_string(), span).into_token_stream()
}

/// A string literal as an expression, which has no written form: it would be read as a path.
fn is_text(expr: &Expr) -> bool {
  match expr {
    Expr::Lit(ExprLit {
      attrs,
      lit: Lit::Str(_),
    }) => attrs.is_empty(),
    Expr::Group(group) => is_text(&group.expr),
    _ => false,
  }
}

impl ToTokens for Arg {
  fn to_tokens(&self, tokens: &mut TokenStream) {
    match self {
      Self::Path(path) => tokens.extend(quote!(#path())),
      Self::Expr(expr) => expr.to_tokens(tokens),
    }
  }
}

impl fmt::Debug for Arg {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_tuple("Arg")
      .field(&self.written().to_string())
      .finish()
  }
}

kind!(Arg, Arg::read, |arg| match arg {
  Arg::Expr(expr) if is_text(expr) => TokenStream::new(),
  arg => arg.written(),
});

/// A function: `"path::to::f"`, or an expression, a closure included.
///
/// As tokens it is the function, which can be called: `#func(value)`.
#[derive(Clone)]
pub enum Func {
  /// A path in quotes.
  Path(ExprPath),
  /// An expression.
  Expr(Expr),
}

impl Func {
  fn read(input: ParseStream<'_>) -> syn::Result<Self> {
    Ok(match Arg::read(input)? {
      Arg::Path(path) => Self::Path(path),
      Arg::Expr(expr) => Self::Expr(expr),
    })
  }

  fn written(&self) -> TokenStream {
    match self {
      Self::Path(path) => quoted(path),
      Self::Expr(expr) => expr.to_token_stream(),
    }
  }
}

impl ToTokens for Func {
  fn to_tokens(&self, tokens: &mut TokenStream) {
    match self {
      Self::Path(path) | Self::Expr(Expr::Path(path)) => path.to_tokens(tokens),
      Self::Expr(expr) => tokens.extend(quote!((#expr))),
    }
  }
}

impl fmt::Debug for Func {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_tuple("Func")
      .field(&self.written().to_string())
      .finish()
  }
}

kind!(Func, Func::read, |func| match func {
  Func::Expr(expr) if is_text(expr) => TokenStream::new(),
  func => func.written(),
});
