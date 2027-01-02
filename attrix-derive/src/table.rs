//! The table, and what of it is asked for by name.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::{Type, spanned::Spanned};

use crate::{
  input::Name,
  model::{Container, Flat, Own, Rest, mixed},
};

impl Container {
  /// The hidden names of attrix.
  pub fn hidden(&self) -> TokenStream {
    let krate = &self.krate;
    quote!(#krate::__private)
  }

  /// `<ty as Value>`, with the error at the type if it is none.
  pub fn value(&self, ty: &Type) -> TokenStream {
    let krate = &self.krate;
    quote_spanned!(mixed(ty.span())=> <#ty as #krate::Value>)
  }

  pub fn words(&self, ty: &Type) -> TokenStream {
    let krate = &self.krate;
    quote_spanned!(mixed(ty.span())=> <#ty as #krate::Words>)
  }

  pub fn rest(&self, ty: &Type) -> TokenStream {
    let krate = &self.krate;
    quote_spanned!(mixed(ty.span())=> <#ty as #krate::Rest>)
  }

  fn entry(&self, own: &Own, one_of: bool) -> TokenStream {
    let (p, ty, name) = (self.hidden(), &own.ty, &own.name.text);
    let mut some = TokenStream::new();
    if one_of || own.default.is_some() || self.default.is_some() {
      some.extend(quote!(required: false,));
    }
    if !own.was.is_empty() {
      let was = own.was.iter().map(|(old, rest)| {
        let old = &old.text;
        quote!((#old, #rest))
      });
      some.extend(quote!(was: &[#(#was),*],));
    }
    if own.no_eq {
      some.extend(quote!(no_eq: true,));
    }
    if let Some(contexts) = &own.no_alone {
      let contexts = texts(contexts);
      some.extend(quote!(no_alone: ::core::option::Option::Some(#contexts),));
    }
    if let Some(contexts) = &own.no_empty {
      let contexts = texts(contexts);
      some.extend(quote!(no_empty: ::core::option::Option::Some(#contexts),));
    }
    if !own.only.is_empty() {
      let only = texts(&own.only);
      some.extend(quote!(only: #only,));
    }
    if let Some(feature) = &own.feature {
      let of = match (&self.library, self.names.first()) {
        (Some(of), _) => quote!(#of),
        (None, Some(name)) => {
          let name = &name.text;
          quote!(#name)
        }
        (None, None) => quote!(::core::env!("CARGO_PKG_NAME")),
      };
      some.extend(quote! {
        feature: ::core::option::Option::Some(#p::Feature {
          name: #feature,
          of: #of,
          on: ::core::cfg!(feature = #feature),
        }),
      });
    }
    if !own.doc.is_empty() {
      let doc = &own.doc;
      some.extend(quote!(doc: #doc,));
    }
    let mut entry = quote_spanned!(mixed(ty.span())=> #p::Entry::of::<#ty>(#name));
    if own.join {
      entry.extend(quote_spanned!(mixed(ty.span())=> .joined::<#ty>()));
    }
    if own.allow_same {
      entry.extend(quote_spanned!(mixed(ty.span())=> .same::<#ty>()));
    }
    match some.is_empty() {
      true => entry,
      false => quote!(#p::Entry { #some ..#entry }),
    }
  }

  fn group(&self, flat: &Flat) -> TokenStream {
    let (p, ty, name) = (self.hidden(), &flat.ty, &flat.name.text);
    let hide = texts(&flat.hide);
    let rename = flat.rename.iter().map(|(own, new)| {
      let (own, new) = (&own.text, &new.text);
      quote!((#own, #new))
    });
    let fix = flat.fix.iter().map(|(own, value)| {
      let own = &own.text;
      quote!((#own, #value))
    });
    let context = flat.context.as_ref().map(|context| {
      let context = &context.text;
      quote!(context: ::core::option::Option::Some(#context),)
    });
    let group = quote_spanned!(mixed(ty.span())=> #p::Group::of::<#ty>(#name));
    quote!(#p::Group { hide: #hide, rename: &[#(#rename),*], fix: &[#(#fix),*], #context ..#group })
  }

  /// Whether the user has to write a word of the group.
  ///
  /// Only a fixed word makes the table count, which may need this very constant where a type holds
  /// itself.
  pub fn requires(&self, flat: &Flat) -> TokenStream {
    let ty = self.words(&flat.ty);
    if self.default.is_some() {
      return quote!(false);
    }
    if flat.fix.is_empty() {
      return quote!(#ty::REQUIRED);
    }
    let group = self.group(flat);
    quote!((#group).requires(#ty::REQUIRED))
  }

  /// The table as it is written. `one_of`: of its words and groups only one may be there.
  pub fn table<'a>(
    &self,
    own: impl Iterator<Item = &'a Own> + Clone,
    flat: impl Iterator<Item = &'a Flat>,
    rest: Option<&Rest>,
    one_of: bool,
  ) -> TokenStream {
    let of = self
      .written_as
      .clone()
      .unwrap_or_else(|| self.ident.to_string());
    let p = self.hidden();
    let rules = own.clone().flat_map(|own| {
      let (p, word, only) = (self.hidden(), &own.name.text, texts(&own.only));
      own.rules.iter().map(move |rule| {
        let link = Ident::new(rule.link, Span::call_site());
        let others = rule.others.iter().map(|(name, _)| &name.text);
        let on = rule.others.iter().filter(|(_, on)| *on);
        let on = on.map(|(name, _)| &name.text);
        let note = &rule.note;
        quote! {
          #p::Rule {
            word: #word,
            only: #only,
            link: #p::Link::#link,
            others: &[#(#others),*],
            on: &[#(#on),*],
            note: #note,
          }
        }
      })
    });
    let rules: Vec<_> = rules.collect();
    let entries = own.map(|own| self.entry(own, one_of));
    let groups = flat.map(|flat| self.group(flat));
    let key = self.key.as_ref().map(|key| {
      let key = &key.text;
      quote!(key: ::core::option::Option::Some(#key),)
    });
    let rest = rest.map(|rest| {
      let (ty, name) = (&rest.ty, &rest.name.text);
      let mut entry = quote_spanned!(mixed(ty.span())=> #p::Entry::rest::<#ty>(#name));
      if rest.allow_same {
        entry.extend(quote_spanned!(mixed(ty.span())=> .same::<#ty>()));
      }
      quote!(rest: &[#entry],)
    });
    let contexts = self.contexts.iter().map(|(name, text)| {
      let name = &name.text;
      quote!((#name, #text))
    });
    let elsewhere = self
      .elsewhere
      .iter()
      .map(|(ty, text)| quote!((#p::table_at::<#ty>, #text)));
    quote! {
      #p::Table {
        of: #of,
        own: &[#(#entries),*],
        groups: &[#(#groups),*],
        rules: &[#(#rules),*],
        choice: #one_of,
        contexts: &[#(#contexts),*],
        elsewhere: &[#(#elsewhere),*],
        #key
        #rest
        ..#p::Table::EMPTY
      }
    }
  }
}

fn texts(names: &[Name]) -> TokenStream {
  let names = names.iter().map(|name| &name.text);
  quote!(&[#(#names),*])
}
