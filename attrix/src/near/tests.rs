use crate::alike::{distance, nearest};

fn near(word: &str, names: &[&str]) -> Option<String> {
  nearest(word, names.iter().copied()).map(str::to_owned)
}

#[test]
fn distances() {
  for (a, b, far) in [
    ("", "", 0),
    ("", "abc", 3),
    ("len", "len", 0),
    ("len", "lenn", 1),
    ("repr", "rper", 1),
    ("kitten", "sitting", 3),
  ] {
    assert_eq!(distance(a.as_bytes(), b.as_bytes()), far, "{a} {b}");
    assert_eq!(distance(b.as_bytes(), a.as_bytes()), far, "{b} {a}");
  }
}

#[test]
fn the_nearest_name_wins() {
  assert_eq!(
    near("lenn", &["tag", "length", "len"]).as_deref(),
    Some("len")
  );
  assert_eq!(near("rper", &["max", "repr"]).as_deref(), Some("repr"));
}

#[test]
fn what_shares_nothing_is_not_near() {
  assert_eq!(near("x", &["y"]), None);
  assert_eq!(near("skip", &["tag", "with"]), None);
  assert_eq!(near("rename", &["required"]), None);
}
