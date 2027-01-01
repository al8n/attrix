#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use proc_macro::TokenStream;

/// Makes a struct a group of words, which an attribute is read into. It expands to nothing yet.
#[proc_macro_derive(Attrix, attributes(attrix))]
pub fn attrix(_input: TokenStream) -> TokenStream {
  TokenStream::new()
}
