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
  assert_eq!(wrong(parse_quote!(union A { a: u8 })), [text]);
}

#[test]
fn words_that_it_does_not_take() {
  let unknown = wrong(parse_quote! {
    #[attrix(nme = x)]
    struct A {}
  });
  assert!(unknown[0].starts_with("unknown word `nme`; it takes `name`, "));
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
        e: Option<A>,
        #[attrix(default = "two words")]
        f: Flag,
      }
    }),
    [
      "`name` is given twice",
      "`hide` is for a group, and needs `flatten`",
      "`default` is for a word, and not for a group that is flattened",
      "only `= true` can be asked for; for a word that must not be there, use `not_with`",
      "`A` cannot be flattened into itself",
      "a quoted value is a path; for text, write an expression such as `String::from(\"..\")`",
    ]
  );
  assert_eq!(
    wrong(parse_quote! {
      struct A { #[attrix(main)] a: u8, #[attrix(main)] b: u8 }
    }),
    ["two fields are `main`, and `= value` can only set one"]
  );
}
