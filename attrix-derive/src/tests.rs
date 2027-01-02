//! What the derive refuses itself. What it writes is tested through `attrix`.

use syn::parse_quote;

use super::expand;

fn wrong(input: syn::DeriveInput) -> Vec<String> {
  let errors = expand(input).expect_err("it is refused");
  errors.into_iter().map(|error| error.to_string()).collect()
}

#[test]
fn what_is_no_struct_with_named_fields() {
  let text = "`Attrix` is for a struct with named fields";
  assert_eq!(
    wrong(parse_quote!(
      struct A(u8);
    )),
    [text]
  );
  assert_eq!(
    wrong(parse_quote!(union A { a: u8 })),
    ["`Attrix` is for a struct with named fields and for an enum"]
  );
}

#[test]
fn words_that_it_does_not_take() {
  let unknown = wrong(parse_quote! {
    #[attrix(nme = x)]
    struct A {}
  });
  assert_eq!(unknown, ["unknown word `nme`, did you mean `name`?"]);
  let unknown = wrong(parse_quote! {
    #[attrix(colour = x)]
    struct A {}
  });
  assert!(unknown[0].starts_with("unknown word `colour`; it takes `name`, "));
  assert_eq!(
    wrong(parse_quote! {
      struct A {
        #[attrix(name = a, name = b)]
        a: Flag,
        #[attrix(hide(x))]
        b: Flag,
        #[attrix(flatten, default)]
        c: B,
        #[attrix(needs(a = false))]
        d: Flag,
        #[attrix(flatten)]
        e: A,
        #[attrix(default = "two words")]
        f: Flag,
        #[attrix(was(h = "x(y)"))]
        g: Flag,
        #[attrix(needs(note = "why"))]
        h: Flag,
        #[attrix(not_with(a = true))]
        i: Flag,
        #[attrix(no_alone())]
        j: Switch,
        #[attrix(no_empty, no_empty(on_type))]
        k: Option<B>,
      }
    }),
    [
      "`name` is given twice",
      "`hide` is for a group, and needs `flatten`",
      "`default` is for a word, and not for a group that is flattened",
      "only `= true` can be asked for; for a word that must not be there, use `not_with`",
      "`A` cannot be flattened into itself",
      "a quoted value is a path; for text, write an expression such as `String::from(\"..\")`",
      "this is a form of the word itself, such as `g(..)`",
      "`needs` names no word",
      "`not_with` takes names alone",
      "unexpected end of input, there is nothing in these parentheses",
      "`no_empty` is given twice",
    ]
  );
  assert_eq!(
    wrong(parse_quote! {
      struct A { #[attrix(main)] a: u8, #[attrix(main)] b: u8 }
    }),
    ["two fields are `main`, and `= value` can only set one"]
  );
}

#[test]
fn what_a_struct_of_an_item_does_not_take() {
  let errors = wrong(parse_quote! {
    #[attrix(name = view, on = DeriveInput)]
    struct A {
      #[attrix(item, needs(a))]
      a: Ident,
      #[attrix(item, carry)]
      b: Vec<Attribute>,
      #[attrix(carry(doc, view))]
      c: Vec<Attribute>,
      #[attrix(item, with(fn = f, write = g))]
      d: u8,
      #[attrix(main)]
      e: u8,
    }
  });
  let starts = [
    "`needs` is for a word, and no word fills this field",
    "a field holds a part of the item or attributes of it",
    "`view` is read into words",
    "`write` is for a word",
    "`main` is for a group of words",
  ];
  assert_eq!(errors.len(), starts.len());
  for (error, start) in errors.iter().zip(starts) {
    assert!(error.starts_with(start), "{error}");
  }

  for (input, start) in [
    (
      parse_quote!(
        #[attrix(on = Field, key = a)]
        struct A {}
      ),
      "`key` is for a group of words, and not for",
    ),
    (
      parse_quote!(
        #[attrix(on = Field, default)]
        struct A {}
      ),
      "`default` is for a group of words, and not for",
    ),
    (
      parse_quote!(
        #[attrix(shapes(struct))]
        struct A {}
      ),
      "`shapes` needs `on = ..`",
    ),
    (
      parse_quote!(
        struct A {
          #[attrix(item)]
          a: Ident,
        }
      ),
      "`item` needs `#[attrix(on = ..)]` on the struct",
    ),
    (
      parse_quote!(
        #[attrix(on = Field)]
        struct A {
          a: Ident,
        }
      ),
      "`a` is a word, and no attribute has it",
    ),
    (
      parse_quote!(
        #[attrix(on = Field)]
        enum A {
          B,
        }
      ),
      "an item is read into a struct.",
    ),
    (
      parse_quote!(
        #[attrix(on = Field, shapes(struct(not_empty)))]
        struct A {}
      ),
      "unknown word `not_empty`",
    ),
    (
      parse_quote!(
        #[attrix(on = Field, shapes(struct, named))]
        struct A {}
      ),
      "`shapes` takes `struct` and `enum` for a type",
    ),
    (
      parse_quote!(
        #[attrix(on = Field, shapes(struct(named), struct(unit)))]
        struct A {}
      ),
      "`struct` is given twice",
    ),
    (
      parse_quote!(
        #[attrix(on = Field, shapes(enum(not_empty), enum(unit)))]
        struct A {}
      ),
      "`enum` is given twice",
    ),
    (
      parse_quote!(
        #[attrix(runtime = ::demo)]
        struct A {}
      ),
      "`runtime` needs `on = ..`",
    ),
    (
      parse_quote!(
        #[attrix(no_runtime)]
        struct A {}
      ),
      "`no_runtime` needs `on = ..`",
    ),
    (
      parse_quote!(
        #[attrix(runtime = ::demo)]
        enum A {
          B,
        }
      ),
      "`runtime` needs `on = ..`",
    ),
    (
      parse_quote!(
        #[attrix(no_runtime)]
        enum A {
          B,
        }
      ),
      "`no_runtime` needs `on = ..`",
    ),
    (
      parse_quote!(
        #[attrix(name = view, on = DeriveInput, runtime = ::demo, no_runtime)]
        struct A {}
      ),
      "`no_runtime` cannot stand beside `runtime`",
    ),
    (
      parse_quote!(
        #[attrix(on = DeriveInput, runtime = ::demo)]
        struct A {}
      ),
      "`runtime` brings the word `crate`, and no attribute has it",
    ),
    (
      parse_quote!(
        #[attrix(name = view, on = DeriveInput, runtime = api::crate)]
        struct A {}
      ),
      "`crate` can stand only at the start of a path",
    ),
    (
      parse_quote!(
        #[attrix(name = view, on = DeriveInput, runtime = ::crate)]
        struct A {}
      ),
      "`crate` can stand only at the start of a path",
    ),
    (
      parse_quote!(
        #[attrix(name = view, on = DeriveInput, runtime = ::demo)]
        struct A {
          #[attrix(name = other)]
          krate: Runtime,
        }
      ),
      "a `Runtime` field takes the word `crate`",
    ),
  ] {
    let errors = wrong(input);
    assert!(errors.len() == 1 && errors[0].contains(start), "{errors:?}");
  }
}

#[test]
fn what_an_enum_does_not_take() {
  assert_eq!(
    wrong(parse_quote! {
      enum A {
        #[attrix(main)]
        A,
        #[attrix(flatten)]
        B,
        #[attrix(default)]
        C(u8),
        #[attrix(default = 3)]
        D,
        E(u8, u8),
        #[attrix(flatten)]
        F(A),
        G(#[attrix(was(x))] u8),
      }
    }),
    [
      "`main`, `join` and the rules are for a field: one variant stands alone",
      "`flatten` is for a variant that holds a group",
      "`default` is for a variant without a value, and has none itself",
      "`default` is for a variant without a value, and has none itself",
      "a variant holds nothing, one value, or named fields",
      "`A` cannot be flattened into itself",
      "`was` stands on the variant, and not on its value",
    ]
  );
  assert_eq!(
    wrong(parse_quote! {
      enum A { #[attrix(default)] B, #[attrix(default)] C }
    }),
    ["two variants are the `default`"]
  );
}

#[test]
fn a_word_is_refused_where_it_stands() {
  for (variant, word) in [
    ("/// Doc.\n #[attrix(was(b), needs(c))] A(u8)", "needs"),
    ("/// Doc.\n #[attrix(flatten)] A", "flatten"),
    ("/// Doc.\n #[other] #[attrix(default)] A(u8)", "default"),
    ("/// Doc.\n #[attrix(was(b), fix(c))] A(u8)", "fix"),
  ] {
    let input = syn::parse_str(&format!("enum E {{ {variant} }}")).expect("an enum");
    let error = expand(input).expect_err("it is refused");
    assert_eq!(error.span().source_text().as_deref(), Some(word));
  }
}

#[test]
fn the_word_of_a_variant() {
  for (name, word) in [
    ("Text", "text"),
    ("OkOrElse", "ok_or_else"),
    ("HTTPServer", "http_server"),
    ("U8", "u8"),
    ("Already_Snake", "already_snake"),
  ] {
    assert_eq!(super::choice::snake_case(name), word);
  }
}

#[test]
fn cases_and_functions() {
  assert_eq!(
    wrong(parse_quote! {
      #[attrix(rename_all = "camelcase")]
      struct A {}
    }),
    ["there is no case `camelcase`, did you mean `camelCase`?"]
  );
  assert_eq!(
    wrong(parse_quote! {
      #[attrix(rename_all = "kebab-case")]
      struct A {}
    }),
    [
      "there is no case `kebab-case`; there are `lowercase`, `UPPERCASE`, `snake_case`, \
       `SCREAMING_SNAKE_CASE`, `camelCase`, `PascalCase`"
    ]
  );
  assert_eq!(
    wrong(parse_quote! {
      struct A {
        #[attrix(skip, name = b)]
        a: u8,
        #[attrix(map(fn = f))]
        b: u8,
        #[attrix(try_map(type = u8))]
        c: u8,
        #[attrix(with = f, map(type = u8, fn = f))]
        d: u8,
        #[attrix(with(type = u8))]
        e: u8,
      }
    }),
    [
      "`name` is for a word, and `skip` leaves none",
      "`map` needs `type`",
      "`try_map` needs `fn`",
      "one of `map`, `try_map` and `with` makes the value",
      "unknown word `type`; it takes `fn`, `write`",
    ]
  );
  assert_eq!(
    wrong(parse_quote! {
      #[attrix(eq = f)]
      struct A { #[attrix(main)] a: u8 }
    }),
    ["`= value` is read by the function of `eq`, and sets no field"]
  );
  assert_eq!(
    wrong(parse_quote! {
      #[attrix(default)]
      enum A { B }
    }),
    ["`default` of an enum stands on one of its variants"]
  );
}

#[test]
fn the_cases() {
  use super::case::Case;
  for (case, field, variant) in [
    (Case::Lower, "max_len", "maxlen"),
    (Case::Upper, "MAX_LEN", "MAXLEN"),
    (Case::Snake, "max_len", "max_len"),
    (Case::ScreamingSnake, "MAX_LEN", "MAX_LEN"),
    (Case::Camel, "maxLen", "maxLen"),
    (Case::Pascal, "MaxLen", "MaxLen"),
  ] {
    assert_eq!(case.of_field("max_len"), field);
    assert_eq!(case.of_variant("max_len"), variant);
  }
}
