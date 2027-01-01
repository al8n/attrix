//! Groups and kinds written by hand, in the shape that the derive is to write.
#![allow(dead_code, unused_imports, unused_macros)]

pub use attrix::{__private as p, read_attributes, read_group};
use attrix::{Cx, Flag, Value, Words, syn};
pub use p::{Entry, Feature, Forms, Group, Link, Rule, Table};
use p::{Slot, Span, State, Word};
use syn::parse::{ParseStream, Parser};

/// A struct that is a group: its words, the groups flattened into it, and its table.
///
/// The entries and groups of the table have the order of the fields. `main` is the word that
/// `= value` sets, and its forms.
macro_rules! group {
  (
    $name:ident { $($own:ident: $ty:ty),* $(,)? } $({ $($flat:ident: $group:ty),* $(,)? })?
    main: $main:expr,
    $($field:ident: $value:expr,)*
  ) => {
    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    struct $name {
      $($own: $ty,)*
      $($($flat: $group,)*)?
    }

    #[allow(unused, clippy::all)]
    const _: () = {
      use attrix::{Cx, Value, Words, __private as p};

      #[derive(Clone, Default)]
      pub struct Draft {
        $($own: <$ty as Value>::Draft,)*
        $($($flat: <$group as Words>::Draft,)*)?
      }

      const MAIN: Option<(&'static str, p::Forms)> = $main;

      impl Words for $name {
        const RAW: p::Table = p::Table { of: stringify!($name), $($field: $value,)* ..p::Table::EMPTY };
        const TABLE: p::Table = Self::RAW.checked();
        const REQUIRED: bool =
          false $(|| <$ty as Value>::REQUIRED)* $($(|| <$group as Words>::REQUIRED)*)?;
        type Draft = Draft;

        fn words_read(draft: &mut Draft, word: p::Word<'_>, cx: &mut Cx) {
          p::read(
            &Self::TABLE,
            word,
            cx,
            |index, word, cx| {
              let mut i = 0;
              $(if index == i {
                return <$ty as Value>::value_read(&mut draft.$own, word, cx);
              }
              i += 1;)*
            },
            |index, word, cx| {
              let mut i = 0;
              $($(if index == i {
                return <$group as Words>::words_read(&mut draft.$flat, word, cx);
              }
              i += 1;)*)?
            },
          )
        }

        fn words_state(draft: &Draft, name: Option<&str>) -> p::State {
          p::state(
            &Self::TABLE,
            name,
            |index| {
              let mut i = 0;
              $(if index == i {
                return <$ty as Value>::value_state(&draft.$own);
              }
              i += 1;)*
              unreachable!()
            },
            |index, name| {
              let mut i = 0;
              $($(if index == i {
                return <$group as Words>::words_state(&draft.$flat, name);
              }
              i += 1;)*)?
              unreachable!()
            },
          )
        }

        fn words_finish(draft: Draft, cx: &mut Cx) -> Option<Self> {
          p::rules(&Self::TABLE, |name| Self::words_state(&draft, Some(name)), cx);
          let mut i = 0;
          $(let $own = <$ty as Value>::value_finish(draft.$own, Self::TABLE.own[i].name, cx);
          i += 1;)*
          $(let mut i = 0;
          $(let $flat = p::finish_group::<$group>(&Self::TABLE.groups[i], draft.$flat, cx);
          i += 1;)*)?
          Some(Self { $($own: $own?,)* $($($flat: $flat?,)*)? })
        }

        fn words_write(&self, out: &mut p::Writer, cx: &mut Cx) {
          let mut i = 0;
          $(p::write_word(&Self::TABLE.own[i], &self.$own, None, out, cx);
          i += 1;)*
          $(let mut i = 0;
          $(p::write_flat(&Self::TABLE.groups[i], &self.$flat, out, cx);
          i += 1;)*)?
        }
      }

      impl Value for $name {
        const FORMS: p::Forms = p::Forms::of_group(
          <Self as Words>::REQUIRED,
          match MAIN {
            Some((_, forms)) => Some(forms),
            None => None,
          },
        );
        const MAIN: Option<&'static str> = match MAIN {
          Some((name, _)) => Some(name),
          None => None,
        };
        const TABLES: () = {
          let _ = &<Self as Words>::TABLE;
        };
        type Draft = p::Nested<Draft>;

        fn value_read(draft: &mut <Self as Value>::Draft, word: p::Word<'_>, cx: &mut Cx) {
          draft.read::<Self>(word, <Self as Value>::MAIN, cx)
        }

        fn value_state(draft: &<Self as Value>::Draft) -> p::State {
          draft.state()
        }

        fn value_finish(
          draft: <Self as Value>::Draft,
          name: &'static str,
          cx: &mut Cx,
        ) -> Option<Self> {
          draft.finish::<Self>(name, cx)
        }

        fn value_write(&self, name: &'static str, out: &mut p::Writer, cx: &mut Cx) {
          p::write_nested(name, self, out, cx)
        }
      }

      const _: &p::Table = &<$name as Words>::TABLE;
    };
  };
}
pub(crate) use group;

macro_rules! plain {
  ($ty:ident($inner:ty), $forms:expr, $read:expr) => {
    #[derive(Clone, Debug)]
    pub struct $ty(pub $inner);

    impl Value for $ty {
      const FORMS: Forms = $forms;
      type Draft = Slot<Self>;

      fn value_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
        let read: fn(ParseStream<'_>) -> syn::Result<$inner> = $read;
        draft.read(word, cx, |word, cx| match word.form {
          p::Form::Alone => None,
          _ => word.parse(cx, read).map(Self),
        });
      }

      fn value_state(draft: &Self::Draft) -> State {
        draft.state()
      }

      fn value_finish(draft: Self::Draft, name: &'static str, cx: &mut Cx) -> Option<Self> {
        draft.finish(name, cx)
      }

      fn value_write(&self, name: &'static str, out: &mut p::Writer, cx: &mut Cx) {
        let value = &self.0;
        p::write_value(name, quote::quote!(#value), out, cx);
      }
    }
  };
}

plain!(Number(u32), Forms::EQ, |input| input
  .parse::<syn::LitInt>()?
  .base10_parse());
plain!(Any(syn::Expr), Forms::EQ, |input| input.parse());
plain!(Ty(syn::Type), Forms::EQ, |input| input.parse());
plain!(Vis(syn::Visibility), Forms::EQ, |input| input.parse());
plain!(On(bool), Forms::EQ, |input| Ok(
  input.parse::<syn::LitBool>()?.value
));
// Leaves what stands behind its first name for somebody else to refuse.
plain!(First(syn::Ident), Forms::EQ.or(Forms::PAREN), |input| input
  .parse());
// The same, in parentheses that it opens itself.
plain!(Inner(syn::Ident), Forms::EQ, |input| {
  let content;
  syn::parenthesized!(content in input);
  content.parse()
});

/// Reads `text` as what stands in `#[x(..)]`, in a context.
pub fn read_in<G: Words>(context: &'static str, text: &str) -> Result<G, Vec<String>> {
  let mut cx = Cx::new(context);
  let tokens = text.parse().expect("tokens");
  let value = read_group::<G>("x", Span::call_site(), tokens, &mut cx);
  let faults: Vec<String> = cx.faults().iter().map(ToString::to_string).collect();
  match value {
    Some(value) if faults.is_empty() => Ok(value),
    _ => Err(faults),
  }
}

pub fn read<G: Words>(text: &str) -> Result<G, Vec<String>> {
  read_in("", text)
}

/// The faults alone.
pub fn faults<G: Words>(text: &str) -> Vec<String> {
  read::<G>(text).err().unwrap_or_default()
}

/// Each fault of an item with its attributes, with the source that it points at and its place.
pub fn marked<G: Words>(source: &str) -> Vec<(String, String, String)> {
  let attrs = syn::Attribute::parse_outer
    .parse_str(source)
    .expect("attributes");
  let mut cx = Cx::default();
  read_attributes::<G>(&["x", "old_x"], Span::call_site(), &attrs, &mut cx);
  let fault = |fault: &attrix::Fault| {
    let span = fault
      .near()
      .unwrap_or_else(|| cx.span(fault.place(), fault.part()));
    let at = span.source_text().unwrap_or_default();
    (fault.to_string(), at, fault.place().to_string())
  };
  cx.faults().iter().map(fault).collect()
}

/// Writes a group as what stands in `#[x(..)]`, in a context.
pub fn write_in<G: Words>(context: &'static str, group: &G) -> Result<String, Vec<String>> {
  let mut cx = Cx::new(context);
  let tokens = attrix::write_group("x", group, &mut cx);
  match cx.faults() {
    [] => Ok(tokens.to_string()),
    faults => Err(faults.iter().map(ToString::to_string).collect()),
  }
}

pub fn write<G: Words>(group: &G) -> Result<String, Vec<String>> {
  write_in("", group)
}

/// A group of the one word `v`.
#[derive(Clone, Debug)]
pub struct One<V>(pub V);

/// A group of the words `v` and `w`.
#[derive(Clone, Debug)]
pub struct Two<V>(pub V, pub Flag);

impl<V: Value> Words for One<V> {
  const RAW: Table = Table {
    of: "One",
    own: &[Entry::of::<V>("v")],
    ..Table::EMPTY
  };
  const TABLE: Table = Self::RAW.checked();
  const REQUIRED: bool = V::REQUIRED;
  type Draft = V::Draft;

  fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    V::value_read(draft, word, cx);
  }

  fn words_state(draft: &Self::Draft, _: Option<&str>) -> State {
    V::value_state(draft)
  }

  fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self> {
    V::value_finish(draft, "v", cx).map(Self)
  }

  fn words_write(&self, out: &mut p::Writer, cx: &mut Cx) {
    p::write_word(&Self::TABLE.own[0], &self.0, None, out, cx);
  }
}

impl<V: Value> Words for Two<V> {
  const RAW: Table = Table {
    of: "Two",
    own: &[Entry::of::<V>("v"), Entry::of::<Flag>("w")],
    ..Table::EMPTY
  };
  const TABLE: Table = Self::RAW.checked();
  const REQUIRED: bool = V::REQUIRED;
  type Draft = (V::Draft, <Flag as Value>::Draft);

  fn words_read(draft: &mut Self::Draft, word: Word<'_>, cx: &mut Cx) {
    match word.name {
      "v" => V::value_read(&mut draft.0, word, cx),
      _ => Flag::value_read(&mut draft.1, word, cx),
    }
  }

  fn words_state(draft: &Self::Draft, _: Option<&str>) -> State {
    V::value_state(&draft.0)
  }

  fn words_finish(draft: Self::Draft, cx: &mut Cx) -> Option<Self> {
    let value = V::value_finish(draft.0, "v", cx);
    let flag = Flag::value_finish(draft.1, "w", cx);
    Some(Self(value?, flag?))
  }

  fn words_write(&self, out: &mut p::Writer, cx: &mut Cx) {
    p::write_word(&Self::TABLE.own[0], &self.0, None, out, cx);
    p::write_word(&Self::TABLE.own[1], &self.1, None, out, cx);
  }
}
