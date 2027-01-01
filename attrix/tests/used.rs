//! Which parameters a type uses.

use attrix::{Used, is_item, name_self, syn, where_clause};
use quote::ToTokens;
use syn::{Generics, Ident, Type, WherePredicate, parse_quote, parse_str};

/// The lifetimes, the types (`T*`: as itself) and the constants that `ty` uses.
fn used(ty: &str) -> (String, bool) {
  let item: syn::ItemStruct = parse_quote! {
    struct Item<'a, 'b: 'a, 'r#type, T: Copy = u8, U, r#type, const N: usize = 1, const M: bool = true>
    where
      U: Iterator;
  };
  let ty: Type = parse_str(ty).expect("a type");
  let used = Used::of(&item.generics, [&ty]);
  let types = used.types().map(|one| {
    let star = used.as_itself().any(|other| other == one);
    format!("{one}{}", if star { "*" } else { "" })
  });
  let all = used.lifetimes().map(ToString::to_string);
  let all = all
    .chain(types)
    .chain(used.constants().map(ToString::to_string));
  let all = all.collect::<Vec<_>>().join(" ");
  assert_eq!(used.is_empty(), all.is_empty());
  (all, used.is_sure())
}

#[test]
fn every_place_that_a_parameter_has() {
  for (ty, all) in [
    ("u8", ""),
    ("&'a str", "'a"),
    ("&'r#type str", "'r#type"),
    ("T", "T*"),
    ("type", ""),
    ("r#type", "type*"),
    ("[T; N]", "T* N"),
    ("[u8; { N + 1 }]", "N"),
    ("Foo<N>", "N"),
    ("Foo<{ if M { 1 } else { 2 } }>", "M"),
    ("Foo<'b, 'static, (T, U), { N }, 3>", "'b T* U* N"),
    ("U::Item", "U"),
    ("<U as Iterator>::Item", "U"),
    ("(U, U::Item)", "U*"),
    ("Map<U::Item, U>", "U*"),
    ("<Vec<T> as IntoIterator>::Item", "T*"),
    ("Box<dyn Iterator<Item = T> + 'a>", "'a T*"),
    ("Box<dyn Iterator<T = u8>>", ""),
    ("impl Iterator<U: Copy> + use<'a, T>", "'a T*"),
    ("for<'c> fn(&'c T, U: u8) -> &'b U", "'b T* U*"),
    ("a::T", ""),
    ("T::U", "T"),
    ("Foo<{ a.N }>", ""),
    ("Foo<{ N == 1 }>", "N"),
    ("Self", ""),
    ("fn() -> !", ""),
  ] {
    let Ok(_) = parse_str::<Type>(ty) else {
      assert_eq!(ty, "type", "{ty}");
      continue;
    };
    let all = all.replace("type*", "r#type*");
    assert_eq!(used(ty), (all, true), "{ty}");
  }
  assert_eq!(used("Vec<make!(T, N)>"), ("T* N".to_owned(), false));
}

#[test]
fn the_item_itself() {
  let generics: Generics = {
    let item: syn::ItemStruct = parse_quote!(
      struct Item<'a, T = u8, const N: usize = 1>;
    );
    item.generics
  };
  let name: Ident = parse_quote!(Item);
  for (ty, is_it) in [
    ("Self", true),
    ("(Self)", true),
    ("Item<'a, T, N>", true),
    ("Item<'a, T, { N }>", true),
    ("Item<'a, N, T>", false),
    ("Item<'a, T>", false),
    ("Item", false),
    ("a::Item<'a, T, N>", false),
    ("Self::Out", false),
    ("Box<Self>", false),
    ("Item<'a, (T), N>", true),
    ("Item<'a, [T], N>", false),
    ("Item<'a, (T,), N>", false),
  ] {
    let ty: Type = parse_str(ty).expect("a type");
    assert_eq!(
      is_item(&ty, &name, &generics),
      is_it,
      "{}",
      ty.to_token_stream()
    );
  }
  let named = name_self(parse_quote!((Self, [Self::A; 2])), &name, &generics);
  let right: Type = parse_quote!((Item::<'a, T, N>, [Item::<'a, T, N>::A; 2]));
  assert_eq!(syn::parse2::<Type>(named).expect("a type"), right);
}

#[test]
fn the_item_itself_with_a_raw_lifetime() {
  let item: syn::ItemStruct = parse_str("struct Item<'r#type>(&'r#type str);").expect("an item");
  let ty: Type = parse_str("Item<'r#type>").expect("a type");
  assert!(is_item(&ty, &item.ident, &item.generics));
}

#[test]
fn a_where_clause_with_more() {
  let item: syn::ItemStruct = parse_quote!(
    struct Item<T, U>
    where
      T: Copy;
  );
  let more: [WherePredicate; 3] = [
    parse_quote!(T: Copy),
    parse_quote!(U: A),
    parse_quote!(U: A),
  ];
  let all = where_clause(&item.generics, more).expect("there are some");
  assert_eq!(all.to_token_stream().to_string(), "where T : Copy , U : A");
  assert!(where_clause(&Generics::default(), []).is_none());
}
