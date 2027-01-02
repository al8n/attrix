//! What is known while an attribute is read, and the faults that are found.

use std::collections::BTreeMap;

use proc_macro2::{Span, TokenStream};

use crate::{
  fault::{Fault, Kind, Part},
  item::Levels,
  place::{Place, State},
  table::{Entry, Group, Step, Table},
};

/// The levels of parentheses that an attribute may have, its own included.
pub(crate) const MAX_DEPTH: usize = 64;

/// What the user wrote for one entry.
struct Written {
  word: String,
  word_span: Span,
  value_span: Span,
  /// It says `= false`.
  off: bool,
}

/// What stands between one pair of parentheses.
struct Level {
  word: String,
  place: Place,
  /// Of a word that stands several times and is read as one: the places of the others.
  also: Vec<Place>,
  /// The number of its first entry. Another struct may have read attributes of the same item.
  first: u32,
  next: u32,
  /// The words that it may have, if it is one of words.
  table: Option<&'static Table>,
  /// The groups of this level that are being read, the outermost first.
  views: Vec<&'static Group>,
  /// The word that makes an optional group be there.
  because: Option<Place>,
}

/// Collects the faults of what is read, and the places.
///
/// One `Cx` may read the attributes of several items, in one context. The author's own errors go into
/// it too, so that the user gets all of them together:
///
/// ```
/// # use attrix::{Attrix, Cx, Flag, syn};
/// #[derive(Attrix, Clone)]
/// #[attrix(name = view)]
/// struct View {
///   skip: Flag,
/// }
///
/// fn read(field: &syn::Field) -> syn::Result<View> {
///   let mut cx = Cx::default();
///   let at = syn::spanned::Spanned::span(field);
///   let view = View::read_attributes(at, &field.attrs, &mut cx);
///   if field.ident.is_none() {
///     cx.add(syn::Error::new(at, "this field needs a name"));
///   }
///   cx.finish(view)
/// }
/// ```
pub struct Cx {
  context: &'static str,
  contexts: &'static [(&'static str, &'static str)],
  levels: Vec<Level>,
  written: BTreeMap<Place, Written>,
  items: Vec<Span>,
  faults: Vec<Fault>,
  /// Those of the macro's author.
  errors: Vec<syn::Error>,
  /// Reads the fixed words of optional groups also where nobody wrote a word of the group.
  pub(crate) checks_fixes: bool,
  /// The words of the item that is read next, if they are no attribute of it.
  pub(crate) args: Option<TokenStream>,
  /// The groups of the items around the one that is read, the outermost first.
  above: Levels,
  /// Gives those of its elements.
  below: Option<fn(&mut Levels)>,
}

impl Default for Cx {
  fn default() -> Self {
    Self::new("")
  }
}

impl Cx {
  /// For a context that the group names which is read, or `""` if it names none.
  pub fn new(context: &'static str) -> Self {
    Self {
      context,
      contexts: &[],
      levels: Vec::new(),
      written: BTreeMap::new(),
      items: Vec::new(),
      faults: Vec::new(),
      errors: Vec::new(),
      checks_fixes: false,
      args: None,
      above: Vec::new(),
      below: None,
    }
  }

  /// The context that is read.
  pub fn context(&self) -> &'static str {
    self.context
  }

  /// Runs in another context, and comes back: the fields of a type are read in another one than the
  /// type, and all of their faults are one error.
  ///
  /// ```
  /// # use attrix::{Attrix, Cx, Flag, syn};
  /// #[derive(Attrix, Clone)]
  /// #[attrix(name = view, contexts(on_type = "a type", on_field = "a field"))]
  /// struct View {
  ///   #[attrix(only(on_field))]
  ///   skip: Flag,
  /// }
  ///
  /// fn read(item: &syn::ItemStruct) -> syn::Result<()> {
  ///   let mut cx = Cx::new("on_type");
  ///   View::read_attributes(item.ident.span(), &item.attrs, &mut cx);
  ///   cx.in_context("on_field", |cx| {
  ///     for field in &item.fields {
  ///       View::read_attributes(syn::spanned::Spanned::span(field), &field.attrs, cx);
  ///     }
  ///   });
  ///   cx.finish(Some(()))
  /// }
  /// # let item = syn::parse_str("#[view(skip)] struct S { #[view(skip)] a: u8 }").unwrap();
  /// # assert_eq!(read(&item).unwrap_err().to_string(), "`skip` is for a field");
  /// ```
  pub fn in_context<R>(&mut self, context: &'static str, run: impl FnOnce(&mut Self) -> R) -> R {
    let old = std::mem::replace(&mut self.context, context);
    let result = run(self);
    self.context = old;
    result
  }

  /// Adds an error of the macro's author.
  pub fn add(&mut self, error: syn::Error) {
    self.errors.push(error);
  }

  /// The value, or `None` and the error is added.
  pub fn check<T>(&mut self, result: syn::Result<T>) -> Option<T> {
    result.map_err(|error| self.add(error)).ok()
  }

  /// All that is wrong so far with what was read. The author's own errors are not among them.
  pub fn faults(&self) -> &[Fault] {
    &self.faults
  }

  /// Mutable access to the faults raised so far, to attach a [`Fault::set_hint`] before turning
  /// them into a [`syn::Error`].
  ///
  /// ```
  /// # use attrix::{Attrix, Cx, Flag, Kind, syn};
  /// #[derive(Attrix, Clone, Debug)]
  /// #[attrix(name = view)]
  /// struct View {
  ///   setter: Flag,
  /// }
  ///
  /// let item: syn::ItemStruct = syn::parse_str("#[view(set)] struct S;").unwrap();
  /// let mut cx = Cx::default();
  /// let value = View::read_attributes(item.ident.span(), &item.attrs, &mut cx);
  /// for fault in cx.faults_mut() {
  ///   if matches!(fault.kind(), Kind::Unknown { word, .. } if word == "set") {
  ///     fault.set_hint("to generate `set_x`, write `setter`");
  ///   }
  /// }
  /// let err = cx.finish(value).unwrap_err();
  /// assert_eq!(err.into_iter().count(), 1);
  /// ```
  pub fn faults_mut(&mut self) -> &mut [Fault] {
    &mut self.faults
  }

  /// All that is wrong so far, each at its token and in the order of the items, and then the author's
  /// own errors. `None` if nothing is wrong.
  pub fn error(&self) -> Option<syn::Error> {
    let errors = |fault: &Fault| {
      let span = fault
        .near
        .unwrap_or_else(|| self.span(&fault.place, fault.part));
      let first = fault.first.as_ref().map(|first| {
        let text = "it is given here first";
        syn::Error::new(self.span(first, Part::Word), text)
      });
      std::iter::once(syn::Error::new(span, fault)).chain(first)
    };
    // The words of a type are read before its elements, and its shape is looked at behind them.
    let mut faults: Vec<_> = self.faults.iter().collect();
    faults.sort_by_key(|fault| fault.place.item());
    let faults = faults.into_iter().flat_map(errors);
    let mut errors = faults.chain(self.errors.iter().cloned());
    let first = errors.next()?;
    Some(errors.fold(first, |mut all, error| {
      all.combine(error);
      all
    }))
  }

  /// The value, if nothing is wrong.
  ///
  /// # Errors
  ///
  /// All faults and all errors that were added, as one error.
  pub fn finish<T>(mut self, value: Option<T>) -> syn::Result<T> {
    if value.is_none() && self.faults.is_empty() && self.errors.is_empty() {
      let text = "there is no value, and no fault that says why".to_owned();
      let place = Place::new((self.items.len() as u32).saturating_sub(1), Vec::new());
      self.fault(&place, Part::Word, Kind::Mistake { text });
    }
    match (self.error(), value) {
      (None, Some(value)) => Ok(value),
      (Some(error), _) => Err(error),
      (None, None) => unreachable!("a value is missing, and the fault for it was just added"),
    }
  }

  /// The span of an entry. Without one, that of the word around it, and at last that of the item.
  pub fn span(&self, place: &Place, part: Part) -> Span {
    let around = std::iter::successors(Some(place.clone()), Place::parent);
    let mut written = around.filter_map(|place| self.written.get(&place));
    match (written.next(), part) {
      (Some(written), Part::Word) => written.word_span,
      (Some(written), Part::Value) => written.value_span,
      (None, _) => {
        let item = self.items.get(place.item() as usize);
        item.copied().unwrap_or_else(Span::call_site)
      }
    }
  }

  /// The places where a word was written below `around`, by the words that lead to it, as the user
  /// wrote them: `["get", "name"]`. For a check that the author makes after the reading.
  ///
  /// `around` is an item, `Place::new(0, vec![])`, or a word of it, as a
  /// [`Given`](crate::Given) has it. One that several entries made has several places:
  ///
  /// ```
  /// # use attrix::{Cx, Given, Place};
  /// fn places<'cx, T>(given: &Given<T>, word: &str, cx: &'cx Cx) -> Vec<&'cx Place> {
  ///   given.places().flat_map(|place| cx.places(place, &[word])).collect()
  /// }
  /// ```
  pub fn places(&self, around: &Place, words: &[&str]) -> Vec<&Place> {
    let leads = |place: &Place| {
      let mut at = place.clone();
      words.iter().rev().all(|word| {
        let is_it = self.written.get(&at).is_some_and(|it| it.word == *word);
        at = at.parent().unwrap_or_default();
        is_it
      })
    };
    let depth = around.path().len() + words.len();
    let below = self.written.range(around..);
    let below = below.take_while(|(place, _)| place.is_in(around));
    let all = below.map(|(place, _)| place);
    all
      .filter(|place| place.path().len() == depth && leads(place))
      .collect()
  }

  /// Adds a fault. Of one entry only the first is kept, since the others follow from it; what is
  /// missing follows from nothing.
  pub(crate) fn fault(&mut self, place: &Place, part: Part, kind: Kind) {
    self.fault_near(place, part, kind, None);
  }

  pub(crate) fn fault_near(&mut self, place: &Place, part: Part, kind: Kind, near: Option<Span>) {
    let again = !place.path().is_empty() && self.faults.iter().any(|old| old.place == *place);
    if again && !matches!(kind, Kind::Missing { .. }) {
      return;
    }
    let inside = self.levels.iter().map(|level| level.word.clone()).collect();
    self.faults.push(Fault {
      place: place.clone(),
      part,
      kind,
      inside,
      near,
      first: None,
      note: "",
      hint: None,
    });
  }

  /// A second one, where only one may be.
  pub(crate) fn fault_twice(&mut self, place: &Place, first: Option<&Place>, kind: Kind) {
    let before = self.faults.len();
    self.fault(place, Part::Word, kind);
    for fault in &mut self.faults[before..] {
      fault.first = first.cloned();
    }
  }

  /// Runs, and gives the faults of it the note of a rule.
  pub(crate) fn noted(&mut self, note: &'static str, run: impl FnOnce(&mut Self)) {
    let before = self.faults.len();
    run(self);
    for fault in &mut self.faults[before..] {
      fault.note = note;
    }
  }

  /// A word that is not there, by its group's own name.
  pub(crate) fn missing(&mut self, own: &'static str) {
    self.missing_as(self.spell(own));
  }

  pub(crate) fn missing_as(&mut self, word: String) {
    self.missing_of(vec![word]);
  }

  /// One of these, by the names that the user writes.
  pub(crate) fn missing_of(&mut self, words: Vec<String>) {
    if words.iter().any(|word| self.is_tried(word)) {
      return;
    }
    let because = self.level().because.clone();
    let word_at = |place: &Place| self.written.get(place).map(|written| written.word.clone());
    let why = because.as_ref().and_then(word_at);
    let place = because.unwrap_or_else(|| self.here());
    let kind = Kind::Missing {
      words,
      because: why,
    };
    self.fault(&place, Part::Word, kind);
  }

  /// Whether an entry of this level has the word, by the name that the user writes, and was refused.
  /// Its fault says more than another one. Without a fault it is the word of another group.
  pub(crate) fn is_tried(&self, word: &str) -> bool {
    let level = self.level();
    let is_here = |place: &Place| {
      let around = place.parent();
      let is_around = |place| place == level.place || level.also.contains(&place);
      place.path().last() >= Some(&level.first) && around.is_some_and(is_around)
    };
    let same = |entry: &Written| {
      entry.word == word
        || level
          .table
          .and_then(|table| table.now(&entry.word, Some(self.context)))
          .is_some_and(|(now, _)| now == word)
    };
    let entries = self.written.iter();
    let mut refused = entries.filter(|(place, entry)| same(entry) && is_here(place));
    refused.any(|(place, _)| self.faults.iter().any(|fault| fault.place.is_in(place)))
  }

  /// Runs, and forgets the faults of it.
  pub(crate) fn unheard<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
    let before = self.faults.len();
    let result = run(self);
    self.faults.truncate(before);
    result
  }

  /// Runs something that reads words which the user did not write, and then forgets where they
  /// stood: their places are those of other words.
  pub(crate) fn apart<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
    let written = std::mem::take(&mut self.written);
    let result = run(self);
    self.written = written;
    result
  }

  /// Runs, and takes the first fault of it out.
  pub(crate) fn caught(&mut self, run: impl FnOnce(&mut Self)) -> Option<Fault> {
    let before = std::mem::take(&mut self.faults);
    run(self);
    let faults = std::mem::replace(&mut self.faults, before);
    faults.into_iter().next()
  }

  /// Whether it is so, and without a fault. Forgets the faults of it.
  pub(crate) fn caught_in(&mut self, run: impl FnOnce(&mut Self) -> bool) -> bool {
    let mut is_so = false;
    let fault = self.caught(|cx| is_so = run(cx));
    is_so && fault.is_none()
  }

  /// Begins the next item.
  pub(crate) fn item(&mut self, span: Span) -> Place {
    Place::new(self.reserve(1, span), Vec::new())
  }

  /// Gives the next `count` numbers to one item and its elements, and returns the first.
  pub(crate) fn reserve(&mut self, count: u32, span: Span) -> u32 {
    let first = self.items.len();
    self.items.resize(first + count as usize, span);
    first as u32
  }

  /// Says where an element stands.
  pub(crate) fn set_item(&mut self, number: u32, span: Span) {
    if let Some(item) = self.items.get_mut(number as usize) {
      *item = span;
    }
  }

  /// Runs for the words of an item that has elements.
  pub(crate) fn above_of<R>(
    &mut self,
    levels: fn(&mut Levels),
    run: impl FnOnce(&mut Self) -> R,
  ) -> R {
    let old = self.below.replace(levels);
    let result = run(self);
    self.below = old;
    result
  }

  /// Runs for the elements of an item that has these words.
  pub(crate) fn under<R>(
    &mut self,
    level: (&'static Table, &'static str),
    run: impl FnOnce(&mut Self) -> R,
  ) -> R {
    self.above.push(level);
    let result = run(self);
    self.above.pop();
    result
  }

  /// The kind of item around this one or in it that has the word.
  pub(crate) fn at_another_item(&self, word: &str) -> Option<&'static str> {
    if self.levels.len() != 1 {
      return None;
    }
    let mut all: Levels = self.above.iter().rev().copied().collect();
    if let Some(below) = self.below {
      below(&mut all);
    }
    let mut all = all.into_iter();
    all
      .find(|(table, _)| table.entry(word, None).is_some())
      .map(|(_, at)| at)
  }

  /// Runs inside a word. What its group calls the contexts goes before what the group above does.
  pub(crate) fn inside<T>(&mut self, table: &Table, run: impl FnOnce(&mut Self) -> T) -> T {
    let outer = self.contexts;
    if !table.contexts.is_empty() {
      self.contexts = table.contexts;
    }
    let value = run(self);
    self.contexts = outer;
    value
  }

  /// The contexts of the group that is read, for the texts.
  pub(crate) fn top(&mut self, contexts: &'static [(&'static str, &'static str)]) -> bool {
    self.contexts = contexts;
    contexts.is_empty() || contexts.iter().any(|(name, _)| *name == self.context)
  }

  /// The places that have a word which this context has not.
  pub(crate) fn contexts_of(&self, entry: &Entry) -> String {
    Self::contexts_in(self.contexts, entry)
  }

  /// The places that have the word, as `table` calls them, which has the word as `name`.
  pub(crate) fn contexts_at(&self, table: &Table, name: &str, entry: &Entry) -> String {
    Self::contexts_in(table.contexts_at(name).unwrap_or(self.contexts), entry)
  }

  fn contexts_in(contexts: &[(&'static str, &'static str)], entry: &Entry) -> String {
    let text = |name: &&'static str| {
      let text = contexts.iter().find(|(context, _)| context == name);
      text.map_or(*name, |(_, text)| text)
    };
    entry.only.iter().map(text).collect::<Vec<_>>().join(" or ")
  }

  pub(crate) fn open(&mut self, word: &str, place: Place) {
    let first = self.behind(&place);
    self.levels.push(Level {
      word: word.to_owned(),
      place,
      also: Vec::new(),
      first,
      next: first,
      table: None,
      views: Vec::new(),
      because: None,
    });
  }

  /// The number behind the last entry that was read of an item. In the parentheses of a word it is 0.
  fn behind(&self, item: &Place) -> u32 {
    if !item.path().is_empty() {
      return 0;
    }
    let next = Place::new(item.item() + 1, Vec::new());
    let last = self.written.range(item..&next).next_back();
    last.map_or(0, |(place, _)| place.path()[0] + 1)
  }

  /// The level is that of several entries, and these are the places of the others.
  pub(crate) fn also(&mut self, places: Vec<Place>) {
    self.level_mut().also = places;
  }

  /// Another attribute of the item goes on counting where the last one ended.
  pub(crate) fn rename_level(&mut self, word: &str) {
    self.level_mut().word = word.to_owned();
  }

  pub(crate) fn close(&mut self) {
    self.levels.pop();
  }

  pub(crate) fn depth(&self) -> usize {
    self.levels.len()
  }

  fn level(&self) -> &Level {
    self
      .levels
      .last()
      .expect("a level is open while a group is read")
  }

  fn level_mut(&mut self) -> &mut Level {
    self
      .levels
      .last_mut()
      .expect("a level is open while a group is read")
  }

  /// The words that the level may have.
  pub(crate) fn takes(&mut self, table: &'static Table) {
    self.level_mut().table = Some(table);
  }

  /// The words of the level around this one, and the word between the two.
  pub(crate) fn above(&self) -> Option<(&'static Table, &str)> {
    let [.., above, here] = &self.levels[..] else {
      return None;
    };
    Some((above.table?, &here.word))
  }

  /// The place of the level.
  pub(crate) fn here(&self) -> Place {
    self.level().place.clone()
  }

  /// The place of the next entry.
  pub(crate) fn next(&mut self) -> Place {
    let level = self.level_mut();
    level.next += 1;
    level.place.child(level.next - 1)
  }

  pub(crate) fn enter(&mut self, place: &Place, word: &str, word_span: Span, value_span: Span) {
    let written = Written {
      word: word.to_owned(),
      word_span,
      value_span,
      off: false,
    };
    self.written.insert(place.clone(), written);
  }

  pub(crate) fn value_at(&mut self, place: &Place, span: Span, off: bool) {
    if let Some(written) = self.written.get_mut(place) {
      written.value_span = span;
      written.off = off;
    }
  }

  /// Runs inside a group, whose names are then seen through it.
  pub(crate) fn through<R>(
    &mut self,
    group: &'static Group,
    run: impl FnOnce(&mut Self) -> R,
  ) -> R {
    self.level_mut().views.push(group);
    let result = self.within(group, run);
    self.level_mut().views.pop();
    result
  }

  /// Runs in the context that a group is read in.
  pub(crate) fn within<R>(&mut self, group: &Group, run: impl FnOnce(&mut Self) -> R) -> R {
    let old = (self.context, self.contexts);
    self.enter_group(group);
    let result = run(self);
    (self.context, self.contexts) = old;
    result
  }

  /// Goes into the context of a group. Where no layer above names the contexts, it names them.
  fn enter_group(&mut self, group: &Group) {
    if let Some(context) = group.context {
      (self.context, self.contexts) = (context, group.table.contexts);
    } else if self.contexts.is_empty() {
      self.contexts = group.table.contexts;
    }
  }

  /// Runs for what stands in the parentheses of a word, in the context that the word's group is
  /// read in.
  pub(crate) fn below<R>(
    &mut self,
    table: &'static Table,
    word: &str,
    run: impl FnOnce(&mut Self) -> R,
  ) -> R {
    let (mut table, mut word) = (table, word);
    let old = (self.context, self.contexts);
    while let Some(Step::Group(index, name)) = table.step(word, Some(self.context)) {
      let group = &table.groups[index];
      self.enter_group(group);
      (table, word) = (group.table, name);
    }
    let result = run(self);
    (self.context, self.contexts) = old;
    result
  }

  /// The groups of this level that are being read or written, the outermost first.
  pub(crate) fn views(&self) -> Vec<&'static Group> {
    self.level().views.clone()
  }

  /// Runs for an optional group that is there because of the word at `place`.
  pub(crate) fn because<R>(&mut self, place: Place, run: impl FnOnce(&mut Self) -> R) -> R {
    let old = self.level_mut().because.replace(place);
    let result = run(self);
    self.level_mut().because = old;
    result
  }

  /// What the user writes for a group's own name.
  pub(crate) fn spell(&self, own: &'static str) -> String {
    let views = self.level().views.iter().rev();
    views.fold(own, |name, group| group.outer(name)).to_owned()
  }

  /// What the user wrote at the place of a group's own name. It is another word if that stands for
  /// this one, as `size` does in `size = 5`.
  pub(crate) fn word_at(&self, place: &Place, own: &'static str) -> String {
    let written = self.written.get(place);
    written.map_or_else(|| self.spell(own), |written| written.word.clone())
  }

  /// The same as [`spell`](Self::spell), and `None` if the user does not have the word.
  pub(crate) fn seen(&self, own: &'static str) -> Option<String> {
    let mut views = self.level().views.iter().rev();
    let name = views.try_fold(own, |name, group| {
      group.shows(name).then(|| group.outer(name))
    });
    name.map(str::to_owned)
  }

  /// Whether a word says `false`, by its group's own name.
  pub(crate) fn is_off(&self, own: &'static str, state: &State) -> bool {
    match state {
      State::No => false,
      State::At(place) => self.written.get(place).is_some_and(|written| written.off),
      State::Fixed => {
        let mut name = own;
        for group in self.level().views.iter().rev() {
          if let Some(value) = group.fixed(name) {
            return value == "false";
          }
          name = group.outer(name);
        }
        false
      }
    }
  }
}
