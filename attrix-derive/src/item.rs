//! The code that is written for a struct that an item is read into.

use proc_macro2::{Ident, Span, TokenStream, TokenTree};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::{
  DeriveInput, Field, Fields, FieldsNamed, GenericParam, Generics, LitStr, Type, Visibility,
  WhereClause, spanned::Spanned,
};

use crate::{
  group,
  input::{Map, Name},
  model::{Body, Container, Words, collect, mixed, runtime_shape},
  own_self,
};

/// A field that is filled from the item.
struct Part {
  ident: Ident,
  ty: Type,
  of: What,
  with: Option<Map>,
}

enum What {
  /// What the type says.
  Item,
  /// The attributes of these names; of none, those that no other field names.
  Carry(Vec<Name>),
}

enum One {
  Part(Box<Part>),
  Word(Ident, Box<Field>, bool),
}

fn field(field: &Field, of: &Container) -> syn::Result<One> {
  let ident = field.ident.clone().expect("the fields have names");
  let words = Words::read(&field.attrs)?;
  if let Some(word) = words.seen(&["main"]) {
    let text = "`main` is for a group of words, and not for a struct that an item is read into";
    return Err(syn::Error::new(word.span, text));
  }
  let is_runtime = words.is_word() && runtime_shape(&field.ty).is_some();
  let Some((carry, with)) = words.part() else {
    return Ok(One::Word(ident, Box::new(field.clone()), is_runtime));
  };
  let own = |name: &&Name| of.names.iter().any(|own| own.text == name.text);
  if let Some(name) = carry.iter().flatten().find(own) {
    let text = format!("`{}` is read into words, and is not handed on", name.text);
    return Err(syn::Error::new(name.span, text));
  }
  Ok(One::Part(Box::new(Part {
    ident,
    ty: field.ty.clone(),
    of: carry.map_or(What::Item, What::Carry),
    with,
  })))
}

pub fn expand(
  of: &Container,
  on: &Type,
  input: &DeriveInput,
  fields: &Fields,
) -> syn::Result<TokenStream> {
  let Fields::Named(named) = fields else {
    let text = "`Attrix` is for a struct with named fields";
    return Err(syn::Error::new(input.ident.span(), text));
  };
  let (mut parts, mut words) = (Vec::new(), Vec::new());
  for one in collect(named.named.iter().map(|one| field(one, of)))? {
    match one {
      One::Part(part) => parts.push(*part),
      One::Word(ident, field, is_runtime) => words.push((ident, *field, is_runtime)),
    }
  }
  if let (Some((ident, _, _)), true) = (words.first(), of.names.is_empty()) {
    let text = format!(
      "`{ident}` is a word, and no attribute has it: give the struct a `name = ..`. \
       A part of the item has `#[attrix(item)]`"
    );
    return Err(syn::Error::new(ident.span(), text));
  }
  if let (Some((_, span)), true) = (&of.runtime, of.names.is_empty()) {
    let text = "`runtime` brings the word `crate`, and no attribute has it: give the struct a \
                `name = ..`";
    return Err(syn::Error::new(*span, text));
  }
  let (krate, p, ident) = (&of.krate, of.hidden(), &of.ident);
  let (generics, args, bounds) = of.generics.split_for_impl();
  let add_runtime = of.runtime.is_some() && !words.iter().any(|(_, _, is_runtime)| *is_runtime);
  // Without words of its own it may still name those of another group, or carry `crate`.
  let (group, beside) = match words.is_empty() && of.elsewhere.is_empty() && !add_runtime {
    true => (quote!(()), None),
    false => {
      let (ty, code) = beside(of, &words, add_runtime)?;
      (ty, Some(code))
    }
  };

  let take = |ty: &Type| quote_spanned!(mixed(ty.span())=> <#ty as #krate::Take<#on>>);
  let locals: Vec<_> = (0..parts.len())
    .map(|i| format_ident!("part_{i}", span = Span::mixed_site()))
    .collect();
  let named: Vec<_> = parts
    .iter()
    .flat_map(|part| match &part.of {
      What::Carry(names) => &names[..],
      What::Item => &[],
    })
    .map(|name| &name.text)
    .collect();
  let names: Vec<_> = of.names.iter().map(|name| &name.text).collect();
  let inner: Vec<_> = parts
    .iter()
    .filter(|part| matches!((&part.of, &part.with), (What::Item, None)))
    .map(|part| take(&part.ty))
    .collect();
  let [at, cx, has_args] =
    ["at", "cx", "has_args"].map(|name| Ident::new(name, Span::mixed_site()));
  let read = parts.iter().map(|part| {
    let ty = &part.ty;
    let attrs = match &part.of {
      What::Item => None,
      What::Carry(carried) if carried.is_empty() => Some(quote! {{
        let named: &[&str] = &[#(#named),*];
        let own: &[&str] = if #has_args { &[] } else { &[#(#names),*] };
        #p::carry_rest(#at, &[named, own], &[#(#inner::holds),*])
      }}),
      What::Carry(carried) => {
        let carried = carried.iter().map(|name| &name.text);
        Some(quote!(#p::carry(#at, &[#(#carried),*])))
      }
    };
    let from = match attrs {
      Some(_) => quote!(#p::Vec<#krate::syn::Attribute>),
      None => quote!(&#on),
    };
    match (&part.with, attrs) {
      (Some(with), attrs) => {
        let (f, given) = (&with.read, attrs.unwrap_or_else(|| quote!(#at.item())));
        let f = own_self::in_tokens(f.clone(), &of.own_self);
        quote_spanned! {Span::mixed_site()=> {
          let read: fn(#from) -> #krate::syn::Result<#ty> = #f;
          #cx.check(read(#given))
        }}
      }
      (None, Some(attrs)) => quote_spanned! {mixed(ty.span())=> {
        let attrs: #ty = #attrs;
        ::core::option::Option::Some(attrs)
      }},
      (None, None) => {
        let take = take(ty);
        quote!(#take::take(#at, #cx))
      }
    }
  });
  let idents = parts.iter().map(|part| &part.ident);
  let of_words = words.iter().map(|(ident, _, _)| ident);
  let name = names.first().map_or("", |name| name.as_str());
  let context = match &of.context {
    Some(Name { text, .. }) => quote!(::core::option::Option::Some(#text)),
    None => quote!(::core::option::Option::None),
  };
  let shapes = of.shapes.as_ref().map(|shapes| {
    let shapes = shapes.tokens(&p);
    quote!(if !#p::shape(#at, &#shapes, #cx) { return ::core::option::Option::None; })
  });
  let ways_in = ways_in(of, on, name);
  let itself = quote_spanned!(mixed(ident.span())=> #ident #args);
  let root = (of.runtime.is_some() || of.no_runtime).then(|| {
    quote! {
      #[automatically_derived]
      impl #generics #p::HasRuntime for #itself #bounds {}
    }
  });
  Ok(quote_spanned! {Span::mixed_site()=>
    #[allow(unused_variables, unreachable_pub, single_use_lifetimes, clippy::needless_update)]
    const _: () = {
      #beside
      #root

      #[automatically_derived]
      impl #generics #p::Grouped for #itself #bounds {
        type Group = #group;
      }

      #[automatically_derived]
      impl #generics #krate::Take<#on> for #itself #bounds {
        fn take(#at: &#krate::At<'_, #on>, #cx: &mut #krate::Cx) -> ::core::option::Option<Self> {
          let #at = &#at.named(#name);
          let #has_args = #p::has_args(#cx);
          let words = #p::words::<#group, #on, Self>(#at, &[#(#names),*], #context, #cx);
          #shapes
          let parts = #p::elements::<#group, #on, _>(#cx, |#cx| {
            #(let #locals = #read;)*
            ::core::option::Option::Some((#(#locals?,)*))
          });
          let (words, (#(#locals,)*)) = (words?, parts?);
          ::core::option::Option::Some(Self { #(#idents: #locals,)* #(#of_words: words.#of_words,)* })
        }

        fn take_off(item: &mut #on) {
          #p::take_off(item, &[#(#names),*]);
          #(#inner::take_off(item);)*
        }

        fn take_off_below(item: &mut #on) {
          #(#inner::take_off_below(item);)*
        }

        fn holds(attr: &#krate::syn::Attribute) -> bool {
          #p::is_one_of(attr, &[#(#names),*]) #(|| #inner::holds(attr))*
        }

        fn levels(all: &mut #p::Levels) {
          all.push((#p::table_at::<Self>(), <#on as #krate::Item>::WHAT));
          #(#inner::levels(all);)*
        }
      }

      #[automatically_derived]
      impl #generics #itself #bounds {
        #ways_in

        /// Takes the attributes off that are read of the elements of the item, for an attribute
        /// macro that gives the item back. Those of the item itself stay, since they may be for
        /// another call of the macro.
        #[allow(dead_code)]
        pub fn take_off(item: &mut #on) {
          #(#inner::take_off_below(item);)*
        }
      }
    };
  })
}

/// The functions that read an item.
fn ways_in(of: &Container, on: &Type, name: &str) -> TokenStream {
  let (krate, p, vis) = (&of.krate, of.hidden(), &of.vis);
  // Words of a context need one that is given, by the struct or by a `Cx`.
  let plain = (of.contexts.is_empty() || of.context.is_some()).then(|| {
    quote! {
      /// Reads the item, with its elements.
      ///
      /// # Errors
      ///
      /// All faults, as one error.
      #[allow(dead_code)]
      #vis fn from_item<'__attrix>(item: &'__attrix #on) -> #krate::syn::Result<Self>
      where
        #p::RuntimeCheck<'__attrix>: #p::Root<Self>,
      {
        #p::from_item(item, #name)
      }

      /// The same for an attribute macro, whose arguments are the words of the item itself.
      ///
      /// # Errors
      ///
      /// All faults, as one error.
      #[allow(dead_code)]
      #vis fn from_args<'__attrix>(
        args: #p::TokenStream,
        item: &'__attrix #on,
      ) -> #krate::syn::Result<Self>
      where
        #p::RuntimeCheck<'__attrix>: #p::Root<Self>,
      {
        #p::from_args(args, item, #name)
      }
    }
  });
  quote! {
    #plain

    /// Reads the item, with its elements, and puts all faults into `cx`.
    #[allow(dead_code)]
    #vis fn read_item<'__attrix>(
      item: &'__attrix #on,
      cx: &mut #krate::Cx,
    ) -> ::core::option::Option<Self>
    where
      #p::RuntimeCheck<'__attrix>: #p::Root<Self>,
    {
      #p::read_item(item, #name, cx)
    }

    /// The same for an attribute macro, whose arguments are the words of the item itself.
    #[allow(dead_code)]
    #vis fn read_args<'__attrix>(
      args: #p::TokenStream,
      item: &'__attrix #on,
      cx: &mut #krate::Cx,
    ) -> ::core::option::Option<Self>
    where
      #p::RuntimeCheck<'__attrix>: #p::Root<Self>,
    {
      #p::read_args(args, item, #name, cx)
    }
  }
}

/// The group of the words, with the parameters that these name: its type, and its code.
fn beside(
  of: &Container,
  words: &[(Ident, Field, bool)],
  add_runtime: bool,
) -> syn::Result<(TokenStream, TokenStream)> {
  let all = words.iter().map(|(_, field, _)| field.to_token_stream());
  let others = of.elsewhere.iter().map(|(ty, _)| ty.to_token_stream());
  let generics = named_in(all.chain(others).collect(), of);
  let group = of.beside(generics);
  let mut named: syn::punctuated::Punctuated<Field, syn::Token![,]> =
    words.iter().map(|(_, field, _)| field.clone()).collect();
  if add_runtime {
    let krate = &of.krate;
    let extra: FieldsNamed = syn::parse_quote!({
      #[attrix(name = crate)]
      __attrix_runtime: ::core::option::Option<#krate::Runtime>
    });
    named.extend(extra.named);
  }
  let fields = Fields::Named(FieldsNamed {
    brace_token: Default::default(),
    named,
  });
  let body = Body::read(&group, &of.ident, &fields)?;
  let code = group::expand(&group, &body);
  let (ident, (_, args, _)) = (&group.ident, group.generics.split_for_impl());
  let marker = group
    .generics
    .params
    .iter()
    .filter_map(|param| match param {
      GenericParam::Lifetime(param) => {
        let lifetime = &param.lifetime;
        Some(quote!(&#lifetime ()))
      }
      GenericParam::Type(param) => {
        let ty = &param.ident;
        Some(quote!(::core::marker::PhantomData<#ty>))
      }
      GenericParam::Const(_) => None,
    });
  let marker = quote!(fn() -> (#(#marker,)*));
  let code = group::hidden_struct(&group, &fields, &marker, &code);
  Ok((quote!(#ident #args), code))
}

/// The parameters that the tokens name, and those that these need.
fn named_in(tokens: TokenStream, of: &Container) -> Generics {
  let generics = &of.generics;
  let name = |param: &GenericParam| match param {
    GenericParam::Lifetime(param) => param.lifetime.to_string(),
    GenericParam::Type(param) => param.ident.to_string(),
    GenericParam::Const(param) => param.ident.to_string(),
  };
  let all: Vec<String> = generics.params.iter().map(name).collect();
  let mut kept = vec![false; all.len()];
  let mut more = vec![tokens];
  let bounds = || {
    let bounds = generics.where_clause.iter();
    bounds.flat_map(|bounds| &bounds.predicates)
  };
  while let Some(tokens) = more.pop() {
    let mut there = names(tokens);
    // In a text it is not put in yet.
    if there.iter().any(|name| name == "Self") {
      there.extend(names(of.own_self.clone()));
    }
    for (i, param) in generics.params.iter().enumerate() {
      if kept[i] || !there.contains(&all[i]) {
        continue;
      }
      kept[i] = true;
      more.push(param.to_token_stream());
      let of_it = bounds().filter(|bound| names(bound.to_token_stream()).contains(&all[i]));
      more.extend(of_it.map(ToTokens::to_token_stream));
    }
  }
  let is_kept = |name: &String| {
    all
      .iter()
      .zip(&kept)
      .any(|(one, kept)| one == name && *kept)
  };
  let params = generics.params.iter().zip(&kept);
  let params = params
    .filter(|(_, kept)| **kept)
    .map(|(param, _)| param.clone());
  let bounds = bounds().filter(|bound| names(bound.to_token_stream()).iter().any(is_kept));
  let bounds: syn::punctuated::Punctuated<_, _> = bounds.cloned().collect();
  Generics {
    params: params.collect(),
    where_clause: (!bounds.is_empty()).then(|| WhereClause {
      where_token: Default::default(),
      predicates: bounds,
    }),
    ..Generics::default()
  }
}

/// Every name and every lifetime in the tokens, and in the texts among them, which may be paths.
fn names(tokens: TokenStream) -> Vec<String> {
  let (mut all, mut is_lifetime) = (Vec::new(), false);
  for token in tokens {
    match &token {
      TokenTree::Group(group) => all.extend(names(group.stream())),
      TokenTree::Ident(ident) if is_lifetime => all.push(format!("'{ident}")),
      TokenTree::Ident(ident) => all.push(ident.to_string()),
      TokenTree::Literal(text) => {
        let text = syn::parse2(text.to_token_stream()).ok();
        let inside = text.and_then(|text: LitStr| text.parse().ok());
        all.extend(inside.map(names).unwrap_or_default());
      }
      _ => {}
    }
    is_lifetime = matches!(&token, TokenTree::Punct(punct) if punct.as_char() == '\'');
  }
  all
}

impl Container {
  /// Of the group beside a struct that an item is read into.
  fn beside(&self, generics: Generics) -> Self {
    let name = self.names.first().map(|name| name.text.clone());
    Self {
      ident: Ident::new(
        &format!("__AttrixWordsOf{}", self.ident),
        mixed(self.ident.span()),
      ),
      written_as: Some(self.ident.to_string()),
      vis: Visibility::Inherited,
      generics,
      own_self: self.own_self.clone(),
      names: Vec::new(),
      contexts: self.contexts.clone(),
      elsewhere: self.elsewhere.clone(),
      key: None,
      rename_all: self.rename_all,
      default: None,
      alone: None,
      eq: None,
      library: self.library.clone().or(name),
      krate: self.krate.clone(),
      on: None,
      context: None,
      shapes: None,
      runtime: self.runtime.clone(),
      no_runtime: false,
    }
  }
}
