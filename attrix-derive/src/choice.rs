//! The code that is written for an enum.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::{DataEnum, Fields, Type, Variant, parse_quote, spanned::Spanned};

use crate::{
  group::{self, draft_name},
  model::{Body, Container, Flat, Own, Words, collect, doc, mixed},
};

/// What a variant holds.
enum Shape {
  /// Nothing: its word alone.
  Unit,
  /// One value, which is that of its word.
  Value,
  /// Fields, which are the words in the parentheses of its word: a struct that is written for it.
  Fields(Box<(Container, Body, Fields)>),
}

/// The variants: those with a word of their own, and those whose words stand there by themselves.
struct Choice {
  own: Vec<(Ident, Own, Shape)>,
  flat: Vec<(Ident, Flat)>,
  /// Those that no word gives.
  skipped: Vec<Ident>,
  /// The variant without a value that nobody has to write.
  default: Option<Ident>,
}

enum Read {
  Own(Box<Own>, Shape),
  Flat(Box<Flat>),
  Skipped,
}

impl Choice {
  fn read(of: &Container, data: &DataEnum) -> syn::Result<Self> {
    let (mut own, mut flat, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    let mut default = None;
    for (variant, read) in collect(data.variants.iter().map(|one| Ok((one, variant(of, one)?))))? {
      let (is_default, read) = read;
      if is_default && default.replace(variant.ident.clone()).is_some() {
        let text = "two variants are the `default`";
        return Err(syn::Error::new(variant.ident.span(), text));
      }
      match read {
        Read::Own(word, shape) => own.push((variant.ident.clone(), *word, shape)),
        Read::Flat(group) => flat.push((variant.ident.clone(), *group)),
        Read::Skipped => skipped.push(variant.ident.clone()),
      }
    }
    Ok(Self {
      own,
      flat,
      skipped,
      default,
    })
  }
}

/// The variant, and whether it is the default.
fn variant(of: &Container, variant: &Variant) -> syn::Result<(bool, Read)> {
  let words = Words::of_variant(&variant.attrs, &variant.fields)?;
  let is_default = words.is_default();
  if words.is_skipped() {
    return Ok((is_default, Read::Skipped));
  }
  let text = snake_case(&variant.ident.to_string());
  let name = crate::input::Name {
    text: of
      .rename_all
      .map_or(text.clone(), |case| case.of_variant(&text)),
    span: variant.ident.span(),
  };
  let one = match &variant.fields {
    Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
      let field = &fields.unnamed[0];
      Words::none(&field.attrs)?;
      Some(field.ty.clone())
    }
    Fields::Unnamed(_) => {
      let text = "a variant holds nothing, one value, or named fields";
      return Err(syn::Error::new(variant.fields.span(), text));
    }
    _ => None,
  };
  if let (Some(ty), true) = (&one, words.is_flat()) {
    let group = words.flat(&of.ident, name, ty.clone())?;
    return Ok((false, Read::Flat(Box::new(group))));
  }
  let krate = &of.krate;
  let (ty, shape): (Type, _) = match (one, &variant.fields) {
    (Some(ty), _) => (ty, Shape::Value),
    (None, Fields::Named(fields)) => {
      let inner = of.variant(&variant.ident);
      let body = Body::read(&inner, &of.ident, &variant.fields)?;
      let (ident, (_, args, _)) = (&inner.ident, inner.generics.split_for_impl());
      let ty = parse_quote!(#ident #args);
      (
        ty,
        Shape::Fields(Box::new((inner, body, Fields::Named(fields.clone())))),
      )
    }
    _ => (parse_quote!(#krate::Flag), Shape::Unit),
  };
  let own = words.own(of, name, ty, doc(&variant.attrs))?;
  Ok((is_default, Read::Own(Box::new(own), shape)))
}

/// `OkOrElse` is `ok_or_else`, and `HTTPServer` is `http_server`.
pub fn snake_case(name: &str) -> String {
  let all: Vec<char> = name.chars().collect();
  let mut text = String::new();
  for (i, letter) in all.iter().enumerate() {
    let before = i.checked_sub(1).map(|i| all[i]);
    let next = all.get(i + 1);
    let begins = before.is_some_and(|before| {
      before != '_' && (!before.is_uppercase() || next.is_some_and(|next| next.is_lowercase()))
    });
    if letter.is_uppercase() && begins {
      text.push('_');
    }
    text.extend(letter.to_lowercase());
  }
  text
}

pub fn expand(of: &Container, data: &DataEnum) -> syn::Result<TokenStream> {
  let choice = Choice::read(of, data)?;
  let structs = choice.own.iter().filter_map(|(_, _, shape)| match shape {
    Shape::Fields(all) => Some(inner(of, &all.0, &all.1, &all.2)),
    _ => None,
  });
  let p = of.hidden();
  let own = choice.own.iter().map(|(_, own, _)| {
    let value = of.value(&own.ty);
    quote!(#value::Draft)
  });
  let flat = choice.flat.iter().map(|(_, flat)| {
    let words = of.words(&flat.ty);
    quote!(#words::Draft)
  });
  let mut fields = vec![(format_ident!("choice"), quote!(#p::Choice))];
  fields.extend(own.chain(flat).enumerate().map(|(i, ty)| (field(i), ty)));
  let fns = choice.own.iter().enumerate();
  let fns = fns.flat_map(|(i, (_, own, _))| of.word_fns(&field(i), own));
  let fns: Vec<_> = fns.chain(of.own_fns()).collect();
  let draft = group::draft(of, &fields, &fns);
  let words = words(of, &choice);
  let none = quote!(::core::option::Option::None);
  let units = choice
    .own
    .iter()
    .any(|(_, _, shape)| matches!(shape, Shape::Unit));
  let short = match units {
    true => quote!(::core::option::Option::Some(#p::Forms::EQ)),
    false => none.clone(),
  };
  let value = group::value(of, &short, &none, false);
  let (ways_in, check) = (group::ways_in(of), group::check(of));
  Ok(quote_spanned! {Span::mixed_site()=>
    #[allow(unused_variables, unreachable_pub, single_use_lifetimes, clippy::needless_update)]
    const _: () = {
      #(#structs)*
      #draft
      #words
      #value
      #ways_in
      #check
    };
  })
}

fn field(index: usize) -> Ident {
  format_ident!("variant_{index}")
}

/// The struct of a variant's fields.
fn inner(of: &Container, inner: &Container, body: &Body, fields: &Fields) -> TokenStream {
  let (ident, name) = (&inner.ident, &of.ident);
  let (_, _, bounds) = inner.generics.split_for_impl();
  let (_, args, _) = of.generics.split_for_impl();
  let fields = fields.iter().map(|field| {
    let (ident, ty) = (&field.ident, &field.ty);
    quote!(#ident: #ty)
  });
  let with_defaults = &inner.generics;
  let code = group::expand(inner, body);
  quote! {
    #[derive(::core::clone::Clone)]
    pub struct #ident #with_defaults #bounds {
      #(#fields,)*
      // Each parameter has to be used, and this variant may not use all.
      __attrix_of: ::core::marker::PhantomData<fn() -> #name #args>,
    }
    #code
  }
}

fn words(of: &Container, choice: &Choice) -> TokenStream {
  let (krate, p, ident) = (&of.krate, of.hidden(), &of.ident);
  let (generics, args, bounds) = of.generics.split_for_impl();
  let (draft, first_flat) = (draft_name(), choice.own.len());
  let table = of.table(
    choice.own.iter().map(|(_, own, _)| own),
    choice.flat.iter().map(|(_, flat)| flat),
    None,
    true,
  );
  let checked = quote_spanned!(mixed(ident.span())=> <Self as #krate::Words>::RAW.checked());
  let values: Vec<_> = choice
    .own
    .iter()
    .map(|(_, own, _)| of.value(&own.ty))
    .collect();
  let groups: Vec<_> = choice
    .flat
    .iter()
    .map(|(_, flat)| of.words(&flat.ty))
    .collect();
  let own = || values.iter().enumerate().map(|(i, ty)| (field(i), ty));
  let flat = || {
    groups
      .iter()
      .enumerate()
      .map(|(i, ty)| (field(first_flat + i), ty))
  };
  let (nothing, no) = (quote!({}), quote!(#p::State::No));
  let read_own = choice.own.iter().enumerate();
  let read_own = read_own.map(|(i, (_, own, _))| of.read_word(&field(i), own));
  let read_own = group::by_index(read_own, &nothing);
  let read_flat = flat().map(|(field, ty)| quote!(#ty::words_read(&mut draft.#field, word, cx)));
  let read_flat = group::by_index(read_flat, &nothing);
  let state_own = own().map(|(field, ty)| quote!(#ty::value_state(&draft.#field)));
  let state_own = group::by_index(state_own, &no);
  let state_flat = flat().map(|(field, ty)| quote!(#ty::words_state(&draft.#field, name)));
  let state_flat = group::by_index(state_flat, &no);

  let some = quote!(::core::option::Option::Some);
  let required = choice.default.is_none();
  let without = match &choice.default {
    Some(variant) => quote!(#some(Self::#variant)),
    None => quote!({
      #p::one_of(&<Self as #krate::Words>::TABLE, cx);
      ::core::option::Option::None
    }),
  };
  let finish_own = choice
    .own
    .iter()
    .zip(own())
    .map(|((variant, own, shape), (field, ty))| {
      let name = &own.name.text;
      let value = quote!(#ty::value_finish(draft.#field, #name, cx)?);
      match shape {
        Shape::Unit => quote!({ #value; #some(Self::#variant) }),
        Shape::Value => {
          let value = of.finish_word(&field, own);
          quote!(#some(Self::#variant(#value?)))
        }
        Shape::Fields(all) => {
          let names: Vec<_> = all.2.iter().map(|field| &field.ident).collect();
          quote!({ let value = #value; #some(Self::#variant { #(#names: value.#names),* }) })
        }
      }
    });
  let finish_flat = choice.flat.iter().enumerate().map(|(i, (variant, flat))| {
    let (field, ty) = (field(first_flat + i), &flat.ty);
    quote! {
      #some(Self::#variant(#p::finish_group::<#ty>(&<Self as #krate::Words>::TABLE.groups[#i], draft.#field, cx)?))
    }
  });
  let finish = group::by_index(
    finish_own.chain(finish_flat),
    &quote!(::core::option::Option::None),
  );

  let write_own = choice
    .own
    .iter()
    .enumerate()
    .map(|(i, (variant, own, shape))| {
      let entry = quote!(&<Self as #krate::Words>::TABLE.own[#i]);
      match shape {
        Shape::Unit => {
          let on = quote!(#krate::Flag(true));
          let default = match own.default {
            Some(_) => quote!(#some(&#on)),
            None => quote!(::core::option::Option::None),
          };
          quote!(Self::#variant => #p::write_word(#entry, &#on, #default, out, cx))
        }
        Shape::Value => match of.to_write(&field(i), own, &quote!(value)) {
          Some(value) => {
            quote!(Self::#variant(value) => #p::write_variant(#entry, #value, out, cx))
          }
          None => quote!(Self::#variant(_) => #p::write_none(#entry, out, cx)),
        },
        Shape::Fields(all) => {
          let names: Vec<_> = all.2.iter().map(|field| &field.ident).collect();
          let locals: Vec<_> = (0..names.len())
            .map(|i| format_ident!("field_{i}"))
            .collect();
          let inner = &all.0.ident;
          quote! {
            Self::#variant { #(#names: #locals),* } => {
              let value = #inner {
                #(#names: ::core::clone::Clone::clone(#locals),)*
                __attrix_of: ::core::marker::PhantomData::<fn() -> Self>,
              };
              #p::write_variant(#entry, &value, out, cx)
            }
          }
        }
      }
    });
  let write_flat = choice.flat.iter().enumerate().map(|(i, (variant, _))| {
    quote!(Self::#variant(value) => #p::write_flat_variant(&<Self as #krate::Words>::TABLE.groups[#i], value, out, cx))
  });
  let of_type = of.ident.to_string();
  let write_skipped = choice.skipped.iter().map(|variant| {
    // The one that nobody has to write is written as nothing.
    match choice.default.as_ref() == Some(variant) {
      true => quote!(Self::#variant => {}),
      false => quote!(Self::#variant { .. } => #p::write_no_word(#of_type, cx)),
    }
  });
  let write = match choice.own.len() + choice.flat.len() + choice.skipped.len() {
    0 => quote!(match *self {}),
    _ => quote!(match self { #(#write_own,)* #(#write_flat,)* #(#write_skipped,)* }),
  };
  quote! {
    #[automatically_derived]
    impl #generics #krate::Words for #ident #args #bounds {
      const RAW: #p::Table = #table;
      const TABLE: #p::Table = #checked;
      const INNER: () = { let _: &[()] = &[#(#values::TABLES,)* #(#groups::INNER),*]; };
      const REQUIRED: bool = #required;
      type Draft = #draft #args;

      fn words_read(draft: &mut <Self as #krate::Words>::Draft, word: #p::Word<'_>, cx: &mut #krate::Cx) {
        if draft.choice.take(&<Self as #krate::Words>::TABLE, &word, cx) {
          #p::read(
            &<Self as #krate::Words>::TABLE,
            word,
            cx,
            |index, word, cx| #read_own,
            |index, word, cx| #read_flat,
          )
        }
      }

      fn words_state(draft: &<Self as #krate::Words>::Draft, name: ::core::option::Option<&str>) -> #p::State {
        #p::state(&<Self as #krate::Words>::TABLE, name, |index| #state_own, |index, name| #state_flat)
      }

      fn words_finish(draft: <Self as #krate::Words>::Draft, cx: &mut #krate::Cx) -> ::core::option::Option<Self> {
        let #some(index) = draft.choice.finish(cx) else {
          return #without;
        };
        #finish
      }

      fn words_write(&self, out: &mut #p::Writer, cx: &mut #krate::Cx) {
        #write
      }
    }
  }
}
