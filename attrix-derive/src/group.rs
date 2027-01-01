//! The code that is written for a struct.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::{Fields, GenericParam, TypeParamBound};

use crate::{
  input::Without,
  model::{Body, Container, Rest, mixed},
};

pub fn expand(of: &Container, body: &Body) -> TokenStream {
  let own = body
    .own
    .iter()
    .map(|(ident, own)| (ident.clone(), of.value(&own.ty)));
  let flat = body
    .flat
    .iter()
    .map(|(ident, flat)| (ident.clone(), of.words(&flat.ty)));
  let rest = body.rest.iter();
  let rest = rest.map(|rest| (rest.ident.clone(), of.value(&rest.ty)));
  let fields = own
    .chain(flat)
    .chain(rest)
    .map(|(ident, ty)| (ident, quote!(#ty::Draft)));
  let fields: Vec<_> = fields.collect();
  let fns: Vec<_> = body
    .own
    .iter()
    .flat_map(|(ident, own)| of.word_fns(ident, own))
    .chain(
      body
        .skipped
        .iter()
        .filter_map(|(ident, field)| of.skipped_fn(ident, field)),
    )
    .chain(of.own_fns())
    .collect();
  let (draft, words) = (draft(of, &fields, &fns), words(of, body));
  let (short, main) = short(of, body);
  let (value, ways_in, check) = (value(of, &short, &main, true), ways_in(of), check(of));
  quote_spanned! {Span::mixed_site()=>
    #[allow(unused_variables, unreachable_pub, single_use_lifetimes, clippy::needless_update)]
    const _: () = {
      #draft
      #words
      #value
      #ways_in
      #check
    };
  }
}

/// The struct that is written beside the author's, with `code` for it. Each parameter has to be used,
/// and its fields may not use all, so that it has one more of the type `marker`. Its `Clone` is written
/// out, since a derive asks for it of each parameter, also of one that no field holds.
pub fn hidden_struct(
  of: &Container,
  fields: &Fields,
  marker: &TokenStream,
  code: &TokenStream,
) -> TokenStream {
  // With the defaults, which the check of the table leaves to the compiler.
  let (ident, generics) = (&of.ident, &of.generics);
  let (impl_generics, args, bounds) = generics.split_for_impl();
  let (names, types): (Vec<_>, Vec<_>) = fields.iter().map(|one| (&one.ident, &one.ty)).unzip();
  quote! {
    pub struct #ident #generics #bounds {
      #(#names: #types,)*
      __attrix_of: ::core::marker::PhantomData<#marker>,
    }

    #[automatically_derived]
    impl #impl_generics ::core::clone::Clone for #ident #args #bounds {
      fn clone(&self) -> Self {
        Self {
          #(#names: ::core::clone::Clone::clone(&self.#names),)*
          __attrix_of: ::core::marker::PhantomData,
        }
      }
    }
    #code
  }
}

pub fn draft_name() -> Ident {
  Ident::new("__AttrixDraft", Span::mixed_site())
}

/// The drafts of all fields. Its impls are written out, since a derive asks for them of each
/// parameter.
pub fn draft(of: &Container, fields: &[(Ident, TokenStream)], fns: &[TokenStream]) -> TokenStream {
  let (draft, (generics, args, bounds)) = (draft_name(), of.generics.split_for_impl());
  // A parameter may be in no word: in a field that is skipped, or made by a function.
  let name = &of.ident;
  let uses = (!of.generics.params.is_empty()).then(|| {
    (
      format_ident!("__attrix_of"),
      quote!(::core::marker::PhantomData<fn() -> #name #args>),
    )
  });
  let fields = || fields.iter().chain(&uses);
  let names: Vec<_> = fields().map(|(name, _)| name).collect();
  let types = fields().map(|(_, ty)| ty);
  let fns = (!fns.is_empty()).then(|| quote!(impl #generics #draft #args #bounds { #(#fns)* }));
  quote! {
    #[doc(hidden)]
    pub struct #draft #generics #bounds { #(#names: #types,)* }

    #[automatically_derived]
    impl #generics ::core::default::Default for #draft #args #bounds {
      fn default() -> Self {
        Self { #(#names: ::core::default::Default::default(),)* }
      }
    }

    #[automatically_derived]
    impl #generics ::core::clone::Clone for #draft #args #bounds {
      fn clone(&self) -> Self {
        Self { #(#names: ::core::clone::Clone::clone(&self.#names),)* }
      }
    }

    #fns
  }
}

/// `match index { 0 => .., 1 => .., _ => rest }`
pub fn by_index(arms: impl Iterator<Item = TokenStream>, rest: &TokenStream) -> TokenStream {
  let arms = arms.enumerate().map(|(i, arm)| quote!(#i => #arm,));
  quote!(match index { #(#arms)* _ => #rest })
}

fn words(of: &Container, body: &Body) -> TokenStream {
  let (krate, p, ident) = (&of.krate, of.hidden(), &of.ident);
  let (generics, args, bounds) = of.generics.split_for_impl();
  let draft = draft_name();
  let own = || {
    body
      .own
      .iter()
      .map(|(ident, own)| (ident, own, of.value(&own.ty)))
  };
  let flat = || {
    body
      .flat
      .iter()
      .map(|(ident, flat)| (ident, flat, of.words(&flat.ty)))
  };
  let table = of.table(
    body.own.iter().map(|(_, own)| own),
    body.flat.iter().map(|(_, flat)| flat),
    body.rest.as_ref(),
    false,
  );
  // At the type's name, where a text of the check then stands.
  let checked = quote_spanned!(mixed(ident.span())=> <Self as #krate::Words>::RAW.checked());
  let required = own().filter(|(_, own, _)| own.default.is_none() && of.default.is_none());
  let required = required.map(|(_, _, ty)| quote!(#ty::REQUIRED));
  let required = required.chain(flat().map(|(_, flat, _)| of.requires(flat)));
  let inner = own().map(|(_, _, ty)| quote!(#ty::TABLES));
  let inner = inner.chain(flat().map(|(_, _, ty)| quote!(#ty::INNER)));
  // It has the index behind the last word.
  let rest = || body.rest.iter().map(|rest| (rest, of.value(&rest.ty)));
  let inner = inner.chain(rest().map(|(_, ty)| quote!(#ty::TABLES)));

  let more = of
    .written_as
    .as_ref()
    .map(|_| quote!(__attrix_of: ::core::marker::PhantomData,));

  let nothing = quote!({});
  let read_own = own().map(|(ident, own, _)| of.read_word(ident, own));
  let read_rest = body.rest.iter().map(|rest| {
    let (ident, ty) = (&rest.ident, of.rest(&rest.ty));
    quote!(#ty::rest_read(&mut draft.#ident, word, cx))
  });
  let read_own = by_index(read_own.chain(read_rest), &nothing);
  let read_flat = flat().map(|(ident, _, ty)| quote!(#ty::words_read(&mut draft.#ident, word, cx)));
  let read_flat = by_index(read_flat, &nothing);
  let no = quote!(#p::State::No);
  let state_own = own().map(|(ident, _, ty)| quote!(#ty::value_state(&draft.#ident)));
  let state_rest = rest().map(|(Rest { ident, .. }, ty)| quote!(#ty::value_state(&draft.#ident)));
  let state_own = by_index(state_own.chain(state_rest), &no);
  let state_flat = flat().map(|(ident, _, ty)| quote!(#ty::words_state(&draft.#ident, name)));
  let state_flat = by_index(state_flat, &no);
  let finish_own = own().map(|(ident, own, _)| of.finish_word(ident, own));
  let finish_flat = flat().enumerate().map(|(i, (ident, flat, _))| {
    let (ty, group) = (&flat.ty, quote!(&<Self as #krate::Words>::TABLE.groups[#i]));
    match of.without(ident, ty, None) {
      Some(default) => quote!(#p::finish_group_or::<#ty>(#group, draft.#ident, cx, || #default)),
      None => quote!(#p::finish_group::<#ty>(#group, draft.#ident, cx)),
    }
  });
  let names: Vec<_> = own()
    .map(|(ident, ..)| ident)
    .chain(flat().map(|(ident, ..)| ident))
    .chain(body.rest.iter().map(|rest| &rest.ident))
    .collect();
  let locals: Vec<_> = (0..names.len())
    .map(|i| format_ident!("field_{i}"))
    .collect();
  let finish_rest = rest().map(|(rest, value)| {
    let (ident, ty, name) = (&rest.ident, &rest.ty, &rest.name.text);
    match of.without(ident, ty, None) {
      Some(default) => quote!(#p::finish_or::<#ty>(draft.#ident, #name, cx, || #default)),
      None => quote!(#value::value_finish(draft.#ident, #name, cx)),
    }
  });
  let finished = finish_own.chain(finish_flat).chain(finish_rest);
  let skipped = body.skipped.iter().map(|(ident, field)| {
    let value = of.without(ident, &field.ty, field.default.as_ref());
    let value = value.or_else(|| of.without(ident, &field.ty, Some(&Without::Own)));
    quote!(#ident: #value,)
  });
  let whole = of.whole();
  let write_own = own().enumerate().map(|(i, (ident, own, _))| {
    let entry = quote!(&<Self as #krate::Words>::TABLE.own[#i]);
    let Some(value) = of.to_write(ident, own, &quote!(&self.#ident)) else {
      return quote!(#p::write_none(#entry, out, cx););
    };
    let field = own.map.as_ref().map_or(&own.ty, |(ty, _)| ty);
    let default = of.without(ident, field, own.default.as_ref());
    let default = default.and_then(|default| of.to_write(ident, own, &quote!(&#default)));
    let default = default.map_or_else(
      || quote!(::core::option::Option::None),
      |value| quote!(::core::option::Option::Some(#value)),
    );
    quote!(#p::write_word(#entry, #value, #default, out, cx);)
  });
  let write_flat = flat().enumerate().map(|(i, (ident, ..))| {
    let group = quote!(&<Self as #krate::Words>::TABLE.groups[#i]);
    match whole {
      Some(_) => quote!(#p::write_flat_or(#group, &self.#ident, &whole.#ident, out, cx);),
      None => quote!(#p::write_flat(#group, &self.#ident, out, cx);),
    }
  });
  let write_rest = body.rest.iter().map(|Rest { ident, .. }| {
    let default = match whole {
      Some(_) => quote!(::core::option::Option::Some(&whole.#ident)),
      None => quote!(::core::option::Option::None),
    };
    let entry = quote!(&<Self as #krate::Words>::TABLE.rest[0]);
    quote!(#p::write_rest(#entry, &self.#ident, #default, out, cx);)
  });
  quote! {
    #[automatically_derived]
    impl #generics #krate::Words for #ident #args #bounds {
      const RAW: #p::Table = #table;
      const TABLE: #p::Table = #checked;
      const INNER: () = { let _: &[()] = &[#(#inner),*]; };
      const REQUIRED: bool = false #(|| #required)*;
      type Draft = #draft #args;

      fn words_read(draft: &mut <Self as #krate::Words>::Draft, word: #p::Word<'_>, cx: &mut #krate::Cx) {
        #p::read(
          &<Self as #krate::Words>::TABLE,
          word,
          cx,
          |index, word, cx| #read_own,
          |index, word, cx| #read_flat,
        )
      }

      fn words_state(draft: &<Self as #krate::Words>::Draft, name: ::core::option::Option<&str>) -> #p::State {
        #p::state(&<Self as #krate::Words>::TABLE, name, |index| #state_own, |index, name| #state_flat)
      }

      fn words_finish(draft: <Self as #krate::Words>::Draft, cx: &mut #krate::Cx) -> ::core::option::Option<Self> {
        let state = |name: &str| Self::words_state(&draft, ::core::option::Option::Some(name));
        #p::rules(&<Self as #krate::Words>::TABLE, state, cx);
        #whole
        #(let #locals = #finished;)*
        ::core::option::Option::Some(Self { #(#names: #locals?,)* #(#skipped)* #more })
      }

      fn words_write(&self, out: &mut #p::Writer, cx: &mut #krate::Cx) {
        #whole
        #(#write_own)*
        #(#write_flat)*
        #(#write_rest)*
      }
    }
  }
}

/// The forms of the word that `= value` sets and its name, if the group has one.
fn short(of: &Container, body: &Body) -> (TokenStream, TokenStream) {
  let none = quote!(::core::option::Option::None);
  // `= value` sets one word as `word = value` does, so the others have to do without one.
  let main = body
    .own
    .iter()
    .find(|(_, own)| own.main && !own.no_eq)
    .map(|(ident, main)| {
      let own = body
        .own
        .iter()
        .filter(|(other, own)| other != ident && own.default.is_none() && of.default.is_none());
      let own = own
        .map(|(_, own)| of.value(&own.ty))
        .map(|ty| quote!(#ty::REQUIRED));
      let flat = body.flat.iter().map(|(_, flat)| of.requires(flat));
      let others = own.chain(flat);
      (
        quote!(false #(|| #others)*),
        of.value(&main.ty),
        &main.name.text,
      )
    });
  match main {
    Some((others, ty, name)) => (
      quote!(if #others { #none } else { ::core::option::Option::Some(#ty::FORMS) }),
      quote!(if #others { #none } else { ::core::option::Option::Some(#name) }),
    ),
    None => (none.clone(), none),
  }
}

/// A group is the value of a word too.
pub fn value(of: &Container, short: &TokenStream, name: &TokenStream, joins: bool) -> TokenStream {
  let (krate, p, ident) = (&of.krate, of.hidden(), &of.ident);
  let (generics, args, bounds) = of.generics.split_for_impl();
  let draft = quote!(<Self as #krate::Words>::Draft);
  let (draft, more, by, finish, write) = match of.short() {
    Some((alone, eq)) => {
      let alone_form = of.alone.as_ref().map(|_| quote!(.or(#p::Forms::ALONE)));
      let eq_form = of.eq.as_ref().map(|_| quote!(.or(#p::Forms::EQ)));
      (
        quote!(#p::Short<#draft, Self>),
        quote!(#alone_form #eq_form),
        quote!(draft.read(word, <Self as #krate::Value>::MAIN, cx, #alone, #eq)),
        quote!(draft.finish(name, cx)),
        quote!(#p::write_short(name, self, #alone, #eq, out, cx)),
      )
    }
    None => (
      quote!(#p::Nested<#draft>),
      TokenStream::new(),
      quote!(draft.read::<Self>(word, <Self as #krate::Value>::MAIN, cx)),
      quote!(draft.finish::<Self>(name, cx)),
      quote!(#p::write_nested(name, self, out, cx)),
    ),
  };
  quote! {
    #[automatically_derived]
    impl #generics #krate::Value for #ident #args #bounds {
      const FORMS: #p::Forms = #p::Forms::of_group(<Self as #krate::Words>::REQUIRED, #short) #more;
      const MAIN: ::core::option::Option<&'static str> = #name;
      const INSIDE: ::core::option::Option<#p::OtherTable> = ::core::option::Option::Some(#p::table_of::<Self>);
      const JOINS: bool = #joins;
      const TABLES: () = { let _ = &<Self as #krate::Words>::TABLE; };
      type Draft = #draft;

      fn value_read(draft: &mut <Self as #krate::Value>::Draft, word: #p::Word<'_>, cx: &mut #krate::Cx) {
        #by
      }

      fn value_state(draft: &<Self as #krate::Value>::Draft) -> #p::State {
        draft.state()
      }

      fn value_also(draft: &<Self as #krate::Value>::Draft) -> #p::Vec<#krate::Place> {
        draft.also()
      }

      fn value_finish(
        draft: <Self as #krate::Value>::Draft,
        name: &'static str,
        cx: &mut #krate::Cx,
      ) -> ::core::option::Option<Self> {
        #finish
      }

      fn value_write(&self, name: &'static str, out: &mut #p::Writer, cx: &mut #krate::Cx) {
        #write
      }
    }
  }
}

/// What a group is read by that has the name of an attribute.
pub fn ways_in(of: &Container) -> Option<TokenStream> {
  let (krate, p, ident, vis) = (&of.krate, of.hidden(), &of.ident, &of.vis);
  let (generics, args, bounds) = of.generics.split_for_impl();
  let names: Vec<_> = of.names.iter().map(|name| &name.text).collect();
  let first = names.first()?;
  // Without a context there is nothing to give it, so only the two with a `Cx` are right.
  let plain = of.contexts.is_empty();
  let from_attributes = plain.then(|| {
    quote! {
      /// Reads every attribute of this group's name, as one. `at` is the span of the item, for a
      /// word that is missing where no attribute stands.
      ///
      /// # Errors
      ///
      /// All faults, as one error.
      #[allow(dead_code)]
      #vis fn from_attributes(
        at: #p::Span,
        attrs: &[#krate::syn::Attribute],
      ) -> #krate::syn::Result<Self> {
        let mut cx = #krate::Cx::default();
        let value = Self::read_attributes(at, attrs, &mut cx);
        cx.finish(value)
      }
    }
  });
  let parse = plain.then(|| {
    quote! {
      #[automatically_derived]
      impl #generics #krate::syn::parse::Parse for #ident #args #bounds {
        fn parse(input: #krate::syn::parse::ParseStream<'_>) -> #krate::syn::Result<Self> {
          let mut cx = #krate::Cx::default();
          let value = Self::read_group(input.parse()?, &mut cx);
          cx.finish(value)
        }
      }
    }
  });
  Some(quote! {
    #[automatically_derived]
    impl #generics #ident #args #bounds {
      #from_attributes

      /// Reads every attribute of this group's name, as one, and puts all faults into `cx`.
      #[allow(dead_code)]
      #vis fn read_attributes(
        at: #p::Span,
        attrs: &[#krate::syn::Attribute],
        cx: &mut #krate::Cx,
      ) -> ::core::option::Option<Self> {
        #krate::read_attributes(&[#(#names),*], at, attrs, cx)
      }

      /// Reads what stands between the parentheses, and puts all faults into `cx`.
      #[allow(dead_code)]
      #vis fn read_group(
        tokens: #p::TokenStream,
        cx: &mut #krate::Cx,
      ) -> ::core::option::Option<Self> {
        #krate::read_group(#first, #p::Span::call_site(), tokens, cx)
      }
    }

    #parse
  })
}

/// Has the table checked by `cargo check`, which looks at no constant that nobody uses. For a group
/// with parameters it takes the defaults, and no words for one that is a group itself.
pub fn check(of: &Container) -> Option<TokenStream> {
  let (krate, ident) = (&of.krate, &of.ident);
  let args = of.generics.params.iter().filter_map(|param| match param {
    GenericParam::Lifetime(_) => Some(Some(quote!('static))),
    // A default may name the parameters before it, so the compiler puts it in.
    GenericParam::Const(param) => param.default.is_none().then_some(None),
    GenericParam::Type(param) if param.default.is_some() => None,
    GenericParam::Type(param) => {
      let is_words = |bound: &TypeParamBound| {
        matches!(bound, TypeParamBound::Trait(bound)
          if bound.path.segments.last().is_some_and(|last| last.ident == "Words"))
      };
      let only_words = param.bounds.len() == 1 && param.bounds.iter().all(is_words);
      Some(only_words.then(|| quote!(())))
    }
  });
  let args = args.collect::<Option<Vec<_>>>()?;
  let args = (!args.is_empty()).then(|| quote!(<#(#args),*>));
  Some(quote_spanned!(mixed(ident.span())=> #krate::check!(#ident #args);))
}
