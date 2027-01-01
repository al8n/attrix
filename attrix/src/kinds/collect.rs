//! The sets of the standard library, which are read as a [`List`].

use std::{
  collections::{BTreeSet, HashSet},
  hash::{BuildHasher, Hash},
};

use crate::{
  cx::Cx,
  kinds::List,
  place::{Place, State},
  read::{Value, Word},
  table::Forms,
  write::{self, Writer},
};

macro_rules! sets {
  ($($set:ident<T $(, $hasher:ident)?>: $($bound:path),*; $sort:literal)*) => {$(
    impl<T: Value $(+ $bound)* $(, $hasher: BuildHasher + Default + Clone)?> Value
      for $set<T $(, $hasher)?>
    {
      const FORMS: Forms = <List<T> as Value>::FORMS;
      const REQUIRED: bool = false;
      const REPEATS: bool = true;
      const TABLES: () = T::TABLES;
      type Draft = <List<T> as Value>::Draft;

      fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        List::<T>::value_read(draft, word, cx);
      }

      fn value_nth(draft: &Self::Draft) -> u16 {
        List::<T>::value_nth(draft)
      }

      fn value_state(draft: &Self::Draft) -> State {
        List::<T>::value_state(draft)
      }

      fn value_also(draft: &Self::Draft) -> Vec<Place> {
        List::<T>::value_also(draft)
      }

      fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
        List::<T>::value_finish(draft, name, cx).map(|list| list.0.into_iter().collect())
      }

      fn value_write(&self, name: &'static str, out: &mut Writer, cx: &mut Cx) {
        write::list(name, self, $sort, out, cx);
      }
    }
  )*};
}

// The order of a hash set is another one in each run, and written code should not be.
sets! {
  BTreeSet<T>: Ord; false
  HashSet<T, H>: Eq, Hash; true
}
