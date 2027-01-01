//! The functions that hold what the author wrote. In one of its own, no name of the written code is
//! there for an expression, and a path in quotes and a closure go the same way.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::Type;

use crate::{
  input::{Map, Through, Without},
  model::{Container, Own, Skipped},
  own_self,
};

impl Container {
  /// The type that the functions belong to.
  fn fns(&self) -> TokenStream {
    let krate = &self.krate;
    quote!(<<Self as #krate::Words>::Draft>)
  }

  /// A path in quotes was no token of the input.
  fn code(&self, tokens: &TokenStream) -> TokenStream {
    own_self::in_tokens(tokens.clone(), &self.own_self)
  }

  fn stream(&self) -> TokenStream {
    let krate = &self.krate;
    quote!(#krate::syn::parse::ParseStream<'_>)
  }

  /// The functions of the type itself.
  pub fn own_fns(&self) -> Vec<TokenStream> {
    let (krate, of) = (&self.krate, &self.own_self);
    let (default, alone) = (Self::default_fn(), Self::alone_fn());
    let mut all = Vec::new();
    for (name, value) in [(default, &self.default), (alone, &self.alone)] {
      if let Some(value) = value {
        let value = self.given(value, &quote!(#of));
        all.push(quote!(fn #name() -> #of { #value }));
      }
    }
    if let Some(eq) = &self.eq {
      let (eq, name, stream) = (self.code(eq), Self::eq_fn(), self.stream());
      all.push(quote_spanned! {Span::mixed_site()=>
        fn #name(input: #stream) -> #krate::syn::Result<#of> {
          let read: fn(#stream) -> #krate::syn::Result<#of> = #eq;
          read(input)
        }
      });
    }
    all
  }

  fn default_fn() -> Ident {
    format_ident!("__attrix_default")
  }

  fn alone_fn() -> Ident {
    format_ident!("__attrix_alone")
  }

  fn eq_fn() -> Ident {
    format_ident!("__attrix_eq")
  }

  /// `let` the one value that has all defaults, if the type gives one.
  pub fn whole(&self) -> Option<TokenStream> {
    self.default.as_ref()?;
    let (fns, name) = (self.fns(), Self::default_fn());
    Some(quote!(let whole = #fns::#name();))
  }

  /// What reads the word alone, and what reads `= ..`, if the type has one of them.
  pub fn short(&self) -> Option<(TokenStream, TokenStream)> {
    if self.alone.is_none() && self.eq.is_none() {
      return None;
    }
    let fns = self.fns();
    let one = |there: bool, name: Ident| match there {
      true => quote!(::core::option::Option::Some(#fns::#name)),
      false => quote!(::core::option::Option::None),
    };
    Some((
      one(self.alone.is_some(), Self::alone_fn()),
      one(self.eq.is_some(), Self::eq_fn()),
    ))
  }

  fn given(&self, value: &Without, ty: &TokenStream) -> TokenStream {
    match value {
      Without::Own => quote!(<#ty as ::core::default::Default>::default()),
      Without::Value(value) => self.code(value),
    }
  }

  /// The functions of a word.
  pub fn word_fns(&self, ident: &Ident, own: &Own) -> Vec<TokenStream> {
    let field = own.map.as_ref().map_or(&own.ty, |(ty, _)| ty);
    let default = own.default.as_ref();
    let default = default.and_then(|value| self.default_of(ident, field, value));
    let map = own.map.iter();
    let map = map.flat_map(|(ty, map)| self.map_fns(ident, ty, &own.ty, map));
    default.into_iter().chain(map).collect()
  }

  /// The function of a field that no word fills.
  pub fn skipped_fn(&self, ident: &Ident, field: &Skipped) -> Option<TokenStream> {
    self.default_of(ident, &field.ty, field.default.as_ref()?)
  }

  fn default_of(&self, ident: &Ident, ty: &Type, value: &Without) -> Option<TokenStream> {
    matches!(value, Without::Value(_)).then(|| {
      let value = self.given(value, &quote!(#ty));
      quote!(fn #ident() -> #ty { #value })
    })
  }

  /// The value of a field that is not written.
  pub fn without(&self, ident: &Ident, ty: &Type, own: Option<&Without>) -> Option<TokenStream> {
    let fns = self.fns();
    match own {
      Some(Without::Own) => Some(quote!(<#ty as ::core::default::Default>::default())),
      Some(Without::Value(_)) => Some(quote!(#fns::#ident())),
      None => {
        self.default.as_ref()?;
        Some(quote!(::core::clone::Clone::clone(&whole.#ident)))
      }
    }
  }

  fn map_fns(&self, ident: &Ident, ty: &Type, from: &Type, map: &Map) -> Vec<TokenStream> {
    let (krate, p) = (&self.krate, self.hidden());
    let (read, write) = (read_fn(ident), write_fn(ident));
    let (f, stream) = (self.code(&map.read), self.stream());
    let result = quote!(::core::result::Result);
    let reads = match map.through {
      Through::Map => quote_spanned! {Span::mixed_site()=>
        fn #read(value: #from) -> #result<#ty, ::std::string::String> {
          let read: fn(#from) -> #ty = #f;
          #result::Ok(read(value))
        }
      },
      Through::TryMap => quote_spanned! {Span::mixed_site()=>
        fn #read(value: #from) -> #result<#ty, ::std::string::String> {
          let read: fn(#from) -> #result<#ty, _> = #f;
          read(value).map_err(|error| ::std::string::ToString::to_string(&error))
        }
      },
      Through::With => quote_spanned! {Span::mixed_site()=>
        fn #read(input: #stream) -> #krate::syn::Result<#from> {
          let read: fn(#stream) -> #krate::syn::Result<#ty> = #f;
          read(input).map(#p::With)
        }
      },
    };
    let to = match map.through {
      Through::With => quote!(#p::TokenStream),
      _ => quote!(#from),
    };
    let writes = map.write.as_ref().map(|g| {
      let g = self.code(g);
      quote_spanned! {Span::mixed_site()=>
        fn #write(value: &#ty) -> #to {
          let write: fn(&#ty) -> #to = #g;
          write(value)
        }
      }
    });
    [Some(reads), writes].into_iter().flatten().collect()
  }

  /// Reads a word into its draft.
  pub fn read_word(&self, ident: &Ident, own: &Own) -> TokenStream {
    match &own.map {
      Some((_, map)) if map.through == Through::With => {
        let (fns, read) = (self.fns(), read_fn(ident));
        quote!(draft.#ident.read(word, cx, |word, cx| word.parse(cx, #fns::#read)))
      }
      _ => {
        let value = self.value(&own.ty);
        quote!(#value::value_read(&mut draft.#ident, word, cx))
      }
    }
  }

  /// The value of a word, as an `Option`.
  pub fn finish_word(&self, ident: &Ident, own: &Own) -> TokenStream {
    let (p, ty, name) = (self.hidden(), &own.ty, &own.name.text);
    let (value, fns) = (self.value(ty), self.fns());
    let field = own.map.as_ref().map_or(ty, |(ty, _)| ty);
    let without = self.without(ident, field, own.default.as_ref());
    let Some((_, map)) = &own.map else {
      return match without {
        Some(default) => quote!(#p::finish_or::<#ty>(draft.#ident, #name, cx, || #default)),
        None => quote!(#value::value_finish(draft.#ident, #name, cx)),
      };
    };
    let default = match without {
      Some(default) => quote!(::core::option::Option::Some(&|| #default)),
      None => quote!(::core::option::Option::None),
    };
    let read = match map.through {
      Through::With => quote!(#p::With::value),
      _ => {
        let read = read_fn(ident);
        quote!(#fns::#read)
      }
    };
    quote!(#p::finish_map::<#ty, #field>(draft.#ident, #name, cx, #default, #read))
  }

  /// A value of a field as one that can be written. `None` if the author gives no function for it.
  pub fn to_write(&self, ident: &Ident, own: &Own, value: &TokenStream) -> Option<TokenStream> {
    let Some((_, map)) = &own.map else {
      return Some(quote!(#value));
    };
    map.write.as_ref()?;
    let (p, fns, write) = (self.hidden(), self.fns(), write_fn(ident));
    Some(match map.through {
      Through::With => quote!(&#p::Raw(#fns::#write(#value))),
      _ => quote!(&#fns::#write(#value)),
    })
  }
}

fn read_fn(ident: &Ident) -> Ident {
  format_ident!("__attrix_read_{ident}")
}

fn write_fn(ident: &Ident) -> Ident {
  format_ident!("__attrix_write_{ident}")
}
