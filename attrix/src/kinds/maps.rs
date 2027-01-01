//! The maps of the standard library, which are read as a [`Named`].

use std::{
  collections::{BTreeMap, HashMap},
  hash::{BuildHasher, Hash},
};

use syn::{Ident, ext::IdentExt};

use crate::{
  cx::Cx,
  kinds::Named,
  place::{Place, State},
  read::{Rest, Value, Word},
  table::{Forms, OtherTable},
  write::{self, Writer},
};

/// The name of a map's entry: an [`Ident`], or a [`String`] without its `r#`.
pub trait Key: Clone {
  #[doc(hidden)]
  fn of(ident: Ident) -> Self;
  /// `None` if it is no name.
  #[doc(hidden)]
  fn ident(&self) -> Option<Ident>;
}

impl Key for Ident {
  fn of(ident: Ident) -> Self {
    ident
  }

  fn ident(&self) -> Option<Ident> {
    Some(self.clone())
  }
}

impl Key for String {
  fn of(ident: Ident) -> Self {
    ident.unraw().to_string()
  }

  fn ident(&self) -> Option<Ident> {
    syn::parse::Parser::parse_str(Ident::parse_any, self).ok()
  }
}

/// The entries as names, in the order of these. `None`, and a fault, if one is none.
fn named<'m, K: Key + 'm, V: Clone + 'm>(
  map: impl Iterator<Item = (&'m K, &'m V)>,
  word: &str,
  cx: &mut Cx,
) -> Option<Named<V>> {
  let all = map.map(|(key, value)| Some((key.ident()?, value.clone())));
  let Some(mut all) = all.collect::<Option<Vec<_>>>() else {
    write::unwritten(word.to_owned(), cx);
    return None;
  };
  all.sort_by_cached_key(|(name, _)| name.to_string());
  Some(Named(all))
}

macro_rules! maps {
  ($($map:ident<K, V $(, $hasher:ident)?>: $($bound:path),*;)*) => {$(
    impl<K: Key $(+ $bound)*, V: Value $(, $hasher: BuildHasher + Default + Clone)?> Value
      for $map<K, V $(, $hasher)?>
    {
      const FORMS: Forms = <Named<V> as Value>::FORMS;
      const REQUIRED: bool = false;
      const TABLES: () = V::TABLES;
      type Draft = <Named<V> as Value>::Draft;

      fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        Named::<V>::value_read(draft, word, cx);
      }

      fn value_nth(draft: &Self::Draft) -> u16 {
        Named::<V>::value_nth(draft)
      }

      fn value_state(draft: &Self::Draft) -> State {
        Named::<V>::value_state(draft)
      }

      fn value_also(draft: &Self::Draft) -> Vec<Place> {
        Named::<V>::value_also(draft)
      }

      fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
        let named = Named::<V>::value_finish(draft, name, cx)?;
        Some(named.0.into_iter().map(|(name, value)| (K::of(name), value)).collect())
      }

      fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
        if let Some(named) = named(self.iter(), &cx.spell(name), cx) {
          named.value_write(name, out, cx);
        }
      }
    }

    impl<K: Key $(+ $bound)*, V: Value $(, $hasher: BuildHasher + Default + Clone)?> Rest
      for $map<K, V $(, $hasher)?>
    {
      const ENTRY: Forms = V::FORMS;
      const AROUND: Option<OtherTable> = V::INSIDE;

      fn rest_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        Named::<V>::rest_read(draft, word, cx);
      }

      fn rest_write(&self, out: &mut Writer, cx: &mut Cx) {
        if let Some(named) = named(self.iter(), stringify!($map), cx) {
          named.rest_write(out, cx);
        }
      }
    }
  )*};
}

maps! {
  BTreeMap<K, V>: Ord;
  HashMap<K, V, H>: Eq, Hash;
}
