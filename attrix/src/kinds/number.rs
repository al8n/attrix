//! Integers.

use std::{num::NonZero, str::FromStr};

use syn::{LitInt, Token, parse::ParseStream};

use crate::kind;

/// `name` is the type's, and `suffix` the one that the literal may have.
fn read<T: FromStr>(input: ParseStream<'_>, name: &str, suffix: &str) -> syn::Result<T> {
  let minus = input.parse::<Option<Token![-]>>()?.map_or("", |_| "-");
  let lit: LitInt = input.parse()?;
  if !lit.suffix().is_empty() && lit.suffix() != suffix {
    let text = format!("`{lit}` is no `{suffix}`, or a comma is missing in it");
    return Err(syn::Error::new(lit.span(), text));
  }
  let number = format!("{minus}{}", lit.base10_digits());
  number
    .parse()
    .map_err(|_| syn::Error::new(lit.span(), format!("the number does not fit `{name}`")))
}

macro_rules! numbers {
  ($($ty:ident)*) => {$(
    kind!(
      $ty,
      |input| read(input, stringify!($ty), stringify!($ty)),
      |number| number.to_string().parse().expect("a number is a token"),
    );
    kind!(
      NonZero<$ty>,
      |input| read(input, concat!("NonZero<", stringify!($ty), ">"), stringify!($ty)),
      |number| number.to_string().parse().expect("a number is a token"),
    );
  )*};
}

numbers!(u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize);
