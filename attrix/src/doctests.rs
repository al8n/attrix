//! What has to stop a compilation. Only a documentation test can show that.

/// A right table, as the control of the others.
///
/// ```
/// use attrix::__private::{Entry, Table};
/// const SKIP: Entry = Entry::of::<attrix::Flag>("skip");
/// const _: Table = Table { of: "Top", own: &[SKIP], ..Table::EMPTY }.checked();
/// ```
///
/// A word that is there twice:
///
/// ```compile_fail,E0080
/// use attrix::__private::{Entry, Table};
/// const SKIP: Entry = Entry::of::<attrix::Flag>("skip");
/// const _: Table = Table { of: "Top", own: &[SKIP, SKIP], ..Table::EMPTY }.checked();
/// ```
struct Twice;

/// A list of what does not stand behind a `=`:
///
/// ```
/// const _: attrix::__private::Forms = <attrix::List<u8> as attrix::Value>::FORMS;
/// ```
///
/// ```compile_fail,E0080
/// const _: attrix::__private::Forms = <attrix::List<attrix::Flag> as attrix::Value>::FORMS;
/// ```
struct NoEntry;

/// The table of what stands in the parentheses, through all that may be around it:
///
/// ```
/// # use attrix::{Cx, Given, List, Value, __private::*};
/// # #[derive(Clone)]
/// # struct Group;
/// # impl Value for Group {
/// #   const FORMS: Forms = Forms::EQ;
/// #   const TABLES: () = ();
/// #   type Draft = ();
/// #   fn value_read(_: &mut (), _: Word<'_>, _: &mut Cx) {}
/// #   fn value_state(_: &()) -> State { State::No }
/// #   fn value_finish(_: (), _: &'static str, _: &mut Cx) -> Option<Self> { None }
/// #   fn value_write(&self, _: &'static str, _: &mut Writer, _: &mut Cx) {}
/// # }
/// const _: () = <Option<Box<List<Given<Group>>>> as Value>::TABLES;
/// ```
///
/// ```compile_fail,E0080
/// # use attrix::{Cx, Given, List, Value, __private::*};
/// # #[derive(Clone)]
/// # struct Group;
/// # impl Value for Group {
/// #   const FORMS: Forms = Forms::EQ;
/// #   const TABLES: () = panic!("a wrong table");
/// #   type Draft = ();
/// #   fn value_read(_: &mut (), _: Word<'_>, _: &mut Cx) {}
/// #   fn value_state(_: &()) -> State { State::No }
/// #   fn value_finish(_: (), _: &'static str, _: &mut Cx) -> Option<Self> { None }
/// #   fn value_write(&self, _: &'static str, _: &mut Writer, _: &mut Cx) {}
/// # }
/// const _: () = <Option<Box<List<Given<Group>>>> as Value>::TABLES;
/// ```
struct Tables;

/// Two words of one name, in a group that says so itself, with no line of the author's:
///
/// ```
/// #[derive(attrix::Attrix, Clone)]
/// struct View { skip: attrix::Flag }
/// #[derive(attrix::Attrix, Clone)]
/// struct Top { skip: attrix::Flag, #[attrix(flatten, hide(skip))] view: View }
/// ```
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct View { skip: attrix::Flag }
/// #[derive(attrix::Attrix, Clone)]
/// struct Top { skip: attrix::Flag, #[attrix(flatten)] view: View }
/// ```
///
/// With a parameter that nobody has settled:
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct View { skip: attrix::Flag }
/// #[derive(attrix::Attrix, Clone)]
/// struct Top<X: attrix::Words> {
///   skip: attrix::Flag,
///   #[attrix(flatten)] view: View,
///   #[attrix(flatten)] extra: X,
/// }
/// ```
///
/// In the parentheses of a word, where the parameter is settled:
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct Inner<X: attrix::Words> { skip: attrix::Flag, #[attrix(flatten)] extra: X }
/// #[derive(attrix::Attrix, Clone)]
/// struct Extra { skip: attrix::Flag }
/// #[derive(attrix::Attrix, Clone)]
/// struct Top { inner: Option<Inner<Extra>> }
/// ```
struct Derived;

/// A group that is read in a context of its own, and not in one that it does not have:
///
/// ```
/// #[derive(attrix::Attrix, Clone)]
/// #[attrix(contexts(on_type, on_field))]
/// struct View { #[attrix(only(on_type))] skip: attrix::Flag }
/// #[derive(attrix::Attrix, Clone)]
/// struct Top { skip: attrix::Flag, #[attrix(flatten(context = on_field))] view: View }
/// ```
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// #[attrix(contexts(on_type, on_field))]
/// struct View { #[attrix(only(on_type))] skip: attrix::Flag }
/// #[derive(attrix::Attrix, Clone)]
/// struct Top { skip: attrix::Flag, #[attrix(flatten(context = on_feld))] view: View }
/// ```
struct InContext;

/// `no_eq` and `no_empty` ask for a form that the word has:
///
/// ```
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   #[attrix(no_eq)]
///   ids: attrix::List<u8>,
/// }
/// ```
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   #[attrix(no_eq)]
///   id: u8,
/// }
/// ```
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   #[attrix(no_empty)]
///   id: u8,
/// }
/// ```
struct Forms;

/// A layer leaves at least one of the words that another one needs:
///
/// ```
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   a: attrix::Flag,
///   b: attrix::Flag,
///   #[attrix(needs_one_of(a, b))]
///   c: attrix::Flag,
/// }
/// #[derive(attrix::Attrix, Clone)]
/// struct Above {
///   #[attrix(flatten, hide(a))]
///   words: Words,
/// }
/// ```
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   a: attrix::Flag,
///   b: attrix::Flag,
///   #[attrix(needs_one_of(a, b))]
///   c: attrix::Flag,
/// }
/// #[derive(attrix::Attrix, Clone)]
/// struct Above {
///   #[attrix(flatten, hide(a, b))]
///   words: Words,
/// }
/// ```
struct NoneLeft;

/// Only what holds a group can be joined:
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   #[attrix(join)]
///   id: Option<u8>,
/// }
/// ```
struct NoGroup;

/// Only one field takes the words that no table knows, its groups counted in:
///
/// ```
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   #[attrix(rest)]
///   others: attrix::Named<attrix::Any>,
/// }
/// #[derive(attrix::Attrix, Clone)]
/// struct Above {
///   #[attrix(flatten)]
///   words: Words,
/// }
/// ```
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   #[attrix(rest)]
///   others: attrix::Named<attrix::Any>,
/// }
/// #[derive(attrix::Attrix, Clone)]
/// struct Above {
///   #[attrix(flatten)]
///   words: Words,
///   #[attrix(rest)]
///   more: attrix::Named<attrix::Any>,
/// }
/// ```
///
/// And none in an enum:
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix, Clone)]
/// struct Words {
///   #[attrix(rest)]
///   others: attrix::Named<attrix::Any>,
/// }
/// #[derive(attrix::Attrix, Clone)]
/// enum Above {
///   #[attrix(flatten)]
///   Words(Words),
/// }
/// ```
struct OneRest;

/// `Runtime` has no `Deref` to `syn::Path` and no `From<syn::Path>`:
///
/// ```compile_fail,E0599
/// let path: attrix::syn::Path = attrix::syn::parse_str("::demo").unwrap();
/// let runtime = attrix::Runtime::new(path);
/// let _ = runtime.segments.len();
/// ```
///
/// ```compile_fail,E0277
/// let path: attrix::syn::Path = attrix::syn::parse_str("::demo").unwrap();
/// let _: attrix::Runtime = path.into();
/// ```
struct RuntimeBounds;

/// A struct read from an item by itself needs `runtime = ..` or `no_runtime`; a part of another
/// reader needs neither:
///
/// ```
/// use attrix::{Attrix, Fields, Flag, Runtime, syn};
///
/// #[derive(Attrix)]
/// #[attrix(name = view, on = syn::DeriveInput, runtime = ::demo)]
/// struct Root {
///   krate: Runtime,
///   #[attrix(item)]
///   fields: Fields<Part>,
/// }
///
/// #[derive(Attrix)]
/// #[attrix(name = view, on = syn::Field)]
/// struct Part {
///   skip: Flag,
/// }
///
/// let item: syn::DeriveInput = syn::parse_str("struct S { #[view(skip)] a: u8 }").unwrap();
/// let root = Root::from_item(&item).unwrap();
/// assert!(root.fields.all[0].skip.0);
/// ```
///
/// ```compile_fail,E0277
/// #[derive(attrix::Attrix)]
/// #[attrix(name = view, on = attrix::syn::DeriveInput)]
/// struct Missing {
///   skip: attrix::Flag,
/// }
///
/// fn read(item: &attrix::syn::DeriveInput) -> attrix::syn::Result<Missing> {
///   Missing::from_item(item)
/// }
/// ```
///
/// ```compile_fail,E0277
/// #[derive(attrix::Attrix)]
/// #[attrix(name = view, on = attrix::syn::DeriveInput)]
/// struct Missing {
///   skip: attrix::Flag,
/// }
///
/// fn read(item: &attrix::syn::DeriveInput, cx: &mut attrix::Cx) -> Option<Missing> {
///   Missing::read_item(item, cx)
/// }
/// ```
///
/// ```compile_fail,E0277
/// #[derive(attrix::Attrix)]
/// #[attrix(name = view, on = attrix::syn::ItemFn)]
/// struct Missing {
///   skip: attrix::Flag,
/// }
///
/// fn read(args: proc_macro2::TokenStream, item: &attrix::syn::ItemFn) -> attrix::syn::Result<Missing> {
///   Missing::from_args(args, item)
/// }
/// ```
///
/// ```compile_fail,E0277
/// #[derive(attrix::Attrix)]
/// #[attrix(name = view, on = attrix::syn::ItemFn)]
/// struct Missing {
///   skip: attrix::Flag,
/// }
///
/// fn read(
///   args: proc_macro2::TokenStream,
///   item: &attrix::syn::ItemFn,
///   cx: &mut attrix::Cx,
/// ) -> Option<Missing> {
///   Missing::read_args(args, item, cx)
/// }
/// ```
///
/// With `runtime = ..`, a separate non-`Runtime` field named `crate` clashes at compile time:
///
/// ```compile_fail,E0080
/// #[derive(attrix::Attrix)]
/// #[attrix(name = view, on = attrix::syn::DeriveInput, runtime = ::demo)]
/// struct Clash {
///   #[attrix(name = crate)]
///   krate: Option<attrix::syn::Path>,
/// }
/// ```
struct RuntimeOnRoot;
