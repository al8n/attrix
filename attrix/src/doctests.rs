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
