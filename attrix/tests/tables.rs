//! What the check of a table refuses. It runs in a constant; here it runs in a test, for its text.
#![allow(dead_code)]

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use attrix::{Attrix, Flag, Words};
use common::*;

/// The text with which a table does not compile.
fn refused(table: Table) -> String {
  let panic = catch_unwind(AssertUnwindSafe(|| {
    let _ = table.checked();
  }))
  .expect_err("the table is wrong");
  match panic.downcast::<String>() {
    Ok(text) => *text,
    Err(panic) => (*panic.downcast::<&str>().expect("a text")).to_owned(),
  }
}

const SKIP: Entry = Entry::of::<Flag>("skip");
const VIS: Entry = Entry::of::<Option<Vis>>("vis");
const TAG: Entry = Entry::of::<Number>("tag");

const VIEW: Table = Table {
  of: "View",
  own: &[SKIP, VIS],
  ..Table::EMPTY
};
const NEEDY: Table = Table {
  of: "Needy",
  own: &[TAG],
  ..Table::EMPTY
};
const SEQ: Table = Table {
  of: "Seq",
  own: &[Entry {
    was: &[("vec", ""), ("members", "")],
    ..Entry::of::<Flag>("seq")
  }],
  ..Table::EMPTY
};
const CONV: Table = Table {
  of: "Conv",
  own: &[
    Entry::of::<Flag>("into"),
    Entry::of::<Option<Any>>("fn"),
    Entry::of::<Option<On>>("try"),
    Entry::of::<Option<Any>>("error"),
  ],
  rules: &[
    Rule {
      word: "into",
      link: Link::NotWith,
      others: &["fn"],
      ..Rule::EMPTY
    },
    Rule {
      word: "try",
      link: Link::Needs,
      others: &["fn"],
      ..Rule::EMPTY
    },
    Rule {
      word: "error",
      link: Link::Needs,
      others: &["try"],
      on: &["try"],
      ..Rule::EMPTY
    },
  ],
  ..Table::EMPTY
};

const fn flat(name: &'static str, table: &'static Table) -> Group {
  Group {
    name,
    table,
    hide: &[],
    rename: &[],
    fix: &[],
    optional: false,
    context: None,
  }
}

const fn top(own: &'static [Entry], groups: &'static [Group]) -> Table {
  Table {
    of: "Top",
    own,
    groups,
    ..Table::EMPTY
  }
}

#[test]
fn a_word_that_is_there_twice() {
  assert_eq!(
    refused(top(&[SKIP, SKIP], &[])),
    "`Top` has the word `skip` twice"
  );
  assert_eq!(
    refused(top(&[SKIP], const { &[flat("view", &VIEW)] })),
    "`Top` has the word `skip` twice: from itself and from its group `view` (`View`); use `hide` \
     or `rename` on one of them"
  );
  const TWO: &[Group] = &[flat("a", &VIEW), flat("b", &VIEW)];
  assert_eq!(
    refused(top(&[], TWO)),
    "`Top` has the word `skip` twice: from its group `a` (`View`) and from its group `b` \
     (`View`); use `hide` or `rename` on one of them"
  );
}

#[test]
fn a_word_that_is_there_twice_two_levels_down() {
  const MIDDLE: Table = Table {
    of: "Middle",
    groups: &[flat("view", &VIEW)],
    ..Table::EMPTY
  };
  assert_eq!(
    refused(top(&[SKIP], const { &[flat("middle", &MIDDLE)] })),
    "`Top` has the word `skip` twice: from itself and from its group `middle` (`Middle`); use \
     `hide` or `rename` on one of them"
  );
}

#[test]
fn a_word_that_is_renamed_onto_another() {
  const GROUPS: &[Group] = &[Group {
    rename: &[("skip", "vis")],
    ..flat("view", &VIEW)
  }];
  assert_eq!(
    refused(top(&[], GROUPS)),
    "`Top` has the word `vis` twice, both from its group `view` (`View`)"
  );
}

#[test]
fn lists_that_name_no_word() {
  const HIDE: &[Group] = &[Group {
    hide: &["skipp"],
    ..flat("view", &VIEW)
  }];
  const RENAME: &[Group] = &[Group {
    rename: &[("skipp", "a")],
    ..flat("view", &VIEW)
  }];
  const FIX: &[Group] = &[Group {
    fix: &[("skipp", "")],
    ..flat("view", &VIEW)
  }];
  for (what, groups) in [("hide", HIDE), ("rename", RENAME), ("fix", FIX)] {
    assert_eq!(
      refused(top(&[], groups)),
      format!(
        "`Top`: `{what}` names the word `skipp`, which the group `view` (`View`) does not have; \
         did you mean `skip`?"
      )
    );
  }
}

#[test]
fn a_word_that_a_lower_layer_has_hidden() {
  const MIDDLE: Table = Table {
    of: "Middle",
    groups: &[Group {
      hide: &["skip"],
      ..flat("view", &VIEW)
    }],
    ..Table::EMPTY
  };
  const AGAIN: &[Group] = &[Group {
    hide: &["skip"],
    ..flat("middle", &MIDDLE)
  }];
  assert_eq!(
    refused(top(&[], AGAIN)),
    "`Top`: `hide` names the word `skip`, which the group `middle` (`Middle`) does not have"
  );
  let _ = top(&[SKIP], const { &[flat("middle", &MIDDLE)] }).checked();
}

#[test]
fn two_things_done_to_one_word() {
  const GROUPS: &[Group] = &[Group {
    hide: &["skip"],
    fix: &[("skip", "")],
    ..flat("view", &VIEW)
  }];
  assert_eq!(
    refused(top(&[], GROUPS)),
    "`Top` names the word `skip` of its group `view` (`View`) twice in `hide`, `rename` and `fix`"
  );
}

#[test]
fn a_required_word_is_fixed_and_not_hidden() {
  const HIDE: &[Group] = &[Group {
    hide: &["tag"],
    ..flat("needy", &NEEDY)
  }];
  const FIX: &[Group] = &[Group {
    fix: &[("tag", "3")],
    ..flat("needy", &NEEDY)
  }];
  assert_eq!(
    refused(top(&[], HIDE)),
    "`Top` hides the word `tag` of its group `needy` (`Needy`), which requires it; use `fix` and \
     give a value"
  );
  let _ = top(&[], FIX).checked();
}

#[test]
fn a_required_word_that_is_not_always_there() {
  let only = refused(top(
    &[Entry {
      only: &["rust"],
      ..TAG
    }],
    &[],
  ));
  assert_eq!(
    only,
    "`Top` requires the word `tag`, which not every context has; use `Option` or give it a default"
  );
  const FEATURE: Option<Feature> = Some(Feature {
    name: "rand",
    of: "lib",
    on: true,
  });
  let feature = refused(top(
    &[Entry {
      feature: FEATURE,
      ..TAG
    }],
    &[],
  ));
  assert_eq!(
    feature,
    "`Top` requires the word `tag`, which needs a feature; use `Option` or give it a default"
  );
}

#[test]
fn words_that_swap_their_names() {
  const SWAP: &[Group] = &[Group {
    rename: &[("skip", "vis"), ("vis", "skip")],
    ..flat("view", &VIEW)
  }];
  let _ = top(&[], SWAP).checked();
}

#[test]
fn earlier_names_are_names() {
  const OWN: &[Entry] = &[Entry::of::<Flag>("members")];
  const PLAIN: &[Group] = &[flat("seq", &SEQ)];
  assert_eq!(
    refused(top(OWN, PLAIN)),
    "`Top` has the word `members` twice: from itself and from its group `seq` (`Seq`); use `hide` \
     or `rename` on one of them; the second is an earlier name of `seq`"
  );
  const HIDE: &[Group] = &[Group {
    hide: &["members"],
    ..flat("seq", &SEQ)
  }];
  let _ = top(OWN, HIDE).checked();
  const GONE: &[Group] = &[Group {
    hide: &["seq"],
    ..flat("seq", &SEQ)
  }];
  let _ = top(OWN, GONE).checked();
}

#[test]
fn words_of_different_contexts_may_share_a_name() {
  const CONTEXTS: Table = Table {
    of: "Top",
    contexts: &[("rust", "Rust"), ("schema", "a schema")],
    ..Table::EMPTY
  };
  const RUST: Entry = Entry {
    only: &["rust"],
    ..SKIP
  };
  const SCHEMA: Entry = Entry {
    only: &["schema"],
    ..SKIP
  };
  let _ = Table {
    own: &[RUST, SCHEMA],
    ..CONTEXTS
  }
  .checked();
  let both = refused(Table {
    own: &[RUST, SKIP],
    ..CONTEXTS
  });
  assert_eq!(both, "`Top` has the word `skip` twice");
  let other = refused(Table {
    own: &[Entry {
      only: &["rest"],
      ..SKIP
    }],
    ..CONTEXTS
  });
  assert_eq!(
    other,
    "`Top` is not read in the context `rest`, which its word `skip` names"
  );
  let bad_no_alone = refused(Table {
    own: const {
      &[Entry {
        no_alone: Some(&["rest"]),
        ..Entry::of::<attrix::Switch>("on")
      }]
    },
    ..CONTEXTS
  });
  assert_eq!(
    bad_no_alone,
    "`Top` is not read in the context `rest`, which its word `on` names"
  );
  let bad_no_empty = refused(Table {
    own: const {
      &[Entry {
        no_empty: Some(&["rest"]),
        ..Entry::of::<Option<attrix::List<u8>>>("ids")
      }]
    },
    ..CONTEXTS
  });
  assert_eq!(
    bad_no_empty,
    "`Top` is not read in the context `rest`, which its word `ids` names"
  );
}

#[test]
fn a_rule_or_a_key_that_names_no_word() {
  const RULES: &[Rule] = &[Rule {
    word: "skip",
    link: Link::Needs,
    others: &["vs"],
    ..Rule::EMPTY
  }];
  let rule = refused(Table {
    rules: RULES,
    ..VIEW
  });
  assert_eq!(
    rule,
    "`View`: a rule of the word `skip` names `vs`, which is no word of it; did you mean `vis`?"
  );
  const GHOST: &[Rule] = &[Rule {
    word: "ghost",
    link: Link::Needs,
    others: &["skip"],
    ..Rule::EMPTY
  }];
  let ghost = refused(Table {
    rules: GHOST,
    ..VIEW
  });
  assert_eq!(
    ghost,
    "`View` has a rule of the word `ghost`, which is no word of it"
  );
  let key = refused(Table {
    key: Some("nam"),
    ..VIEW
  });
  assert_eq!(key, "`View`: `key` names `nam`, which is no word of it");
}

#[test]
fn a_hidden_word_that_another_needs() {
  const HIDE: &[Group] = &[Group {
    hide: &["fn"],
    ..flat("conv", &CONV)
  }];
  assert_eq!(
    refused(top(&[], HIDE)),
    "`Top` hides the word `fn` of its group `conv` (`Conv`), which `try` needs; hide that too, or \
     use `fix`"
  );
  const ALL: &[Group] = &[Group {
    hide: &["fn", "try", "error"],
    ..flat("conv", &CONV)
  }];
  let _ = top(&[], ALL).checked();
}

#[test]
fn a_rule_goes_up_through_renames() {
  const MIDDLE: Table = Table {
    of: "Middle",
    groups: &[Group {
      rename: &[("fn", "with"), ("try", "may_fail")],
      ..flat("conv", &CONV)
    }],
    ..Table::EMPTY
  };
  const HIDE: &[Group] = &[Group {
    hide: &["with"],
    ..flat("middle", &MIDDLE)
  }];
  assert_eq!(
    refused(top(&[], HIDE)),
    "`Top` hides the word `with` of its group `middle` (`Middle`), which `may_fail` needs; hide \
     that too, or use `fix`"
  );
}

#[test]
fn fixes_that_contradict_a_rule() {
  const BOTH: &[Group] = &[Group {
    fix: &[("into", ""), ("fn", "f")],
    ..flat("conv", &CONV)
  }];
  assert_eq!(
    refused(top(&[], BOTH)),
    "`Top` gives a value to `fn` that the rule of `into` in its group `conv` (`Conv`) does not allow"
  );
  const OFF: &[Group] = &[Group {
    fix: &[("try", "false")],
    ..flat("conv", &CONV)
  }];
  assert_eq!(
    refused(top(&[], OFF)),
    "`Top` gives a value to `try` that the rule of `error` in its group `conv` (`Conv`) does not \
     allow"
  );
}

#[test]
fn fixes_of_two_layers_that_contradict_a_rule() {
  const MIDDLE: Table = Table {
    of: "Middle",
    groups: &[Group {
      fix: &[("into", "")],
      ..flat("conv", &CONV)
    }],
    ..Table::EMPTY
  };
  const TOP: &[Group] = &[Group {
    fix: &[("fn", "f")],
    ..flat("middle", &MIDDLE)
  }];
  assert_eq!(
    refused(top(&[], TOP)),
    "`Top` gives a value to `fn` that the rule of `into` in its group `middle` (`Middle`) does not \
     allow"
  );
}

#[test]
fn the_readme_table() {
  const OWN: &[Entry] = &[Entry {
    doc: "The tag.",
    ..TAG
  }];
  const GROUPS: &[Group] = &[Group {
    rename: &[("skip", "omit")],
    hide: &["vis"],
    ..flat("view", &VIEW)
  }];
  assert_eq!(
    top(OWN, GROUPS).markdown(),
    "| Word | |\n|---|---|\n| `tag` | The tag. |\n| `omit` |  |\n"
  );
}

/// As large as a table may be, checked in a constant.
const LARGE: Table = {
  const NAMES: [&str; 250] = {
    const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz0123456789";
    let mut names = [""; 250];
    let mut i = 0;
    while i < 250 {
      // Each is another piece, by its start and its length.
      let (_, rest) = DIGITS.split_at(i % 50);
      let (name, _) = rest.split_at(1 + i / 50);
      names[i] = match str::from_utf8(name) {
        Ok(name) => name,
        Err(_) => panic!("ascii"),
      };
      i += 1;
    }
    names
  };
  static WORDS: [Entry; 250] = {
    let mut words = [SKIP; 250];
    let mut i = 0;
    while i < 250 {
      // The alphabet is there twice, so the second one is only for another context.
      let only: &[&str] = if i % 50 < 26 { &["first"] } else { &["second"] };
      words[i] = Entry {
        only,
        ..Entry::of::<Flag>(NAMES[i])
      };
      i += 1;
    }
    words
  };
  Table {
    of: "Large",
    own: &WORDS,
    ..Table::EMPTY
  }
  .checked()
};

#[test]
fn a_large_table_is_checked_by_the_compiler() {
  assert_eq!(LARGE.own.len(), 250);
}

// A group that holds itself: a table has no word of what stands in the parentheses.
#[derive(Attrix, Clone, Debug)]
struct Label {
  string: Flag,
  list: Option<Box<Label>>,
}
attrix::check!(Label);

#[test]
fn a_group_that_holds_itself() {
  assert!(Label::TABLE.contexts.is_empty());
  let label = read::<Label>("list(list(string))").expect("a label");
  assert!(label.list.expect("a list").list.expect("a list").string.0);
}

#[test]
fn a_fixed_word_that_the_context_does_not_have() {
  const INNER: Table = Table {
    of: "Inner",
    own: &[Entry {
      only: &["a"],
      ..SKIP
    }],
    contexts: &[("a", "a"), ("b", "b")],
    ..Table::EMPTY
  };
  const fn fixed(context: &'static str) -> Group {
    Group {
      fix: &[("skip", "")],
      context: Some(context),
      ..flat("inner", &INNER)
    }
  }
  assert_eq!(
    refused(top(&[], const { &[fixed("b")] })),
    "`Top`: `fix` names the word `skip`, which the group `inner` (`Inner`) does not have in the \
     context `b`"
  );
  let _ = top(&[], const { &[fixed("a")] }).checked();
}
