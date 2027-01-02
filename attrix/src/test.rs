//! Helpers for tests of macros that generate code.

use proc_macro2::{Delimiter, Ident, Spacing, TokenStream, TokenTree};
use syn::{Path, ext::IdentExt};

/// Returns every path in `tokens` that begins with `path` and does not continue with `__private`.
///
/// Walks into parenthesized, bracketed, braced and invisible groups, and finds paths with or
/// without a leading `::`. A bare single-segment identifier without a leading or trailing `::`
/// (such as a local variable or field name) is not treated as a path.
///
/// ```
/// use attrix::{Runtime, test::beside_private};
/// use quote::quote;
/// use syn::parse_quote;
///
/// let krate = Runtime::new(parse_quote!(::demo));
/// let good = quote!(fn f() -> #krate::Row { #krate::Row::new() });
/// assert!(beside_private(good, krate.root()).is_empty());
///
/// let bad = quote!(fn f() -> ::demo::Row { #krate::Row::new() });
/// assert_eq!(beside_private(bad, krate.root()), ["::demo::Row"]);
/// ```
pub fn beside_private(tokens: TokenStream, path: &Path) -> Vec<String> {
  let target: Vec<String> = path
    .segments
    .iter()
    .map(|segment| segment.ident.unraw().to_string())
    .collect();
  if target.is_empty() {
    return Vec::new();
  }
  let mut found = Vec::new();
  scan(tokens, &target, &mut found);
  found
}

fn scan(tokens: TokenStream, target: &[String], found: &mut Vec<String>) {
  let trees: Vec<TokenTree> = tokens.into_iter().collect();
  let mut i = 0;
  let mut blocked = false;
  while i < trees.len() {
    match &trees[i] {
      TokenTree::Group(group) => {
        scan(group.stream(), target, found);
        i += 1;
        blocked = false;
      }
      TokenTree::Punct(punct) if punct.as_char() == '.' || punct.as_char() == '\'' => {
        i += 1;
        blocked = true;
      }
      _ if !blocked && starts_path(&trees, i) => {
        let (leading, segs, next) = read_path(&trees, i);
        let use_tree = is_use_tree(&trees, next);
        if (leading || segs.len() > 1 || use_tree)
          && segs.len() >= target.len()
          && segs[..target.len()] == *target
          && segs.get(target.len()).map(String::as_str) != Some("__private")
        {
          let text = if leading {
            format!("::{}", segs.join("::"))
          } else {
            segs.join("::")
          };
          found.push(text);
        }
        i = next;
        blocked = false;
      }
      _ => {
        i += 1;
        blocked = false;
      }
    }
  }
}

fn is_path_sep(trees: &[TokenTree], i: usize) -> bool {
  matches!(
    trees.get(i..i + 2),
    Some([TokenTree::Punct(a), TokenTree::Punct(b)])
      if a.as_char() == ':' && a.spacing() == Spacing::Joint && b.as_char() == ':'
  )
}

fn is_path_segment(ident: &Ident) -> bool {
  let raw = ident.to_string();
  matches!(raw.as_str(), "crate" | "self" | "super" | "Self")
    || syn::parse_str::<Ident>(&raw).is_ok()
}

fn starts_path(trees: &[TokenTree], i: usize) -> bool {
  matches!(trees.get(i), Some(TokenTree::Ident(ident)) if is_path_segment(ident))
    || (is_path_sep(trees, i)
      && matches!(trees.get(i + 2), Some(TokenTree::Ident(ident)) if is_path_segment(ident)))
}

fn read_path(trees: &[TokenTree], mut i: usize) -> (bool, Vec<String>, usize) {
  let leading = if is_path_sep(trees, i) {
    i += 2;
    true
  } else {
    false
  };
  let mut segs = Vec::new();
  if let Some(TokenTree::Ident(ident)) = trees.get(i) {
    segs.push(ident.unraw().to_string());
    i += 1;
  }
  while is_path_sep(trees, i) {
    let Some(TokenTree::Ident(ident)) = trees.get(i + 2) else {
      break;
    };
    if !is_path_segment(ident) {
      break;
    }
    segs.push(ident.unraw().to_string());
    i += 3;
  }
  (leading, segs, i)
}

fn is_use_tree(trees: &[TokenTree], i: usize) -> bool {
  is_path_sep(trees, i)
    && matches!(
      trees.get(i + 2),
      Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace
    )
    || (is_path_sep(trees, i)
      && matches!(trees.get(i + 2), Some(TokenTree::Punct(p)) if p.as_char() == '*'))
}
