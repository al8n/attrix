//! Kinds: how one value is read, and how it is written.

/// Makes a type the value of a word: how it is read, and how it is written.
///
/// Of a word with the type `T`, `kind!(T, read, write)` reads what stands after `word =`, and
/// `kind!(T(..), read, write)` what stands in `word(..)`. `read` is a
/// `fn(ParseStream<'_>) -> syn::Result<T>` and `write` a `fn(&T) -> TokenStream`, and what `write`
/// gives has to be read as the same value again.
///
/// `read` takes the tokens that belong to the value, and no more. What it leaves before the next
/// comma is a fault, which it does not have to look for. It does not have to look into groups
/// without delimiters, as a `macro_rules!` variable arrives in, either.
///
/// ```
/// use attrix::syn;
/// use quote::ToTokens;
///
/// /// `range = 1..=3`
/// #[derive(Clone)]
/// struct Range(syn::ExprRange);
///
/// attrix::kind!(Range, |input| input.parse().map(Range), |range| range.0.to_token_stream());
/// ```
#[macro_export]
macro_rules! kind {
  ($ty:ident(..), $read:expr, $write:expr $(,)?) => {
    $crate::kind!(@impl $ty, PAREN, $read, |name, tokens, out, _| out.paren(name, tokens), $write);
  };
  (@impl $ty:ty, $form:ident, $read:expr, $out:expr, $write:expr) => {
    impl $crate::Value for $ty {
      const FORMS: $crate::__private::Forms = $crate::__private::Forms::$form;
      type Draft = $crate::__private::Slot<Self>;

      fn value_read(
        draft: &mut Self::Draft,
        word: $crate::__private::Word<'_>,
        cx: &mut $crate::Cx,
      ) {
        let read: fn($crate::syn::parse::ParseStream<'_>) -> $crate::syn::Result<Self> = $read;
        draft.read(word, cx, |word, cx| word.parse(cx, read));
      }

      fn value_state(draft: &Self::Draft) -> $crate::__private::State {
        draft.state()
      }

      fn value_finish(
        draft: Self::Draft,
        name: &'static str,
        cx: &mut $crate::Cx,
      ) -> ::core::option::Option<Self> {
        draft.finish(name, cx)
      }

      fn value_write(
        &self,
        name: &'static str,
        out: &mut $crate::__private::Writer,
        cx: &mut $crate::Cx,
      ) {
        let write: fn(&Self) -> $crate::__private::TokenStream = $write;
        let put: fn(
          &'static str,
          $crate::__private::TokenStream,
          &mut $crate::__private::Writer,
          &mut $crate::Cx,
        ) = $out;
        put(name, write(self), out, cx);
      }
    }
  };
  ($ty:ty, $read:expr, $write:expr $(,)?) => {
    $crate::kind!(@impl $ty, EQ, $read, $crate::__private::write_value, $write);
  };
}
