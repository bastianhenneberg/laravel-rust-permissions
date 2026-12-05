//! The package's messages, listed once for the application's translations.

use std::collections::BTreeSet;

use laravel_rust_permissions::MESSAGES;

/// Every `pub const NAME: &str = "…";` in `source`, as the name `MESSAGES` would give it and its text, also when
/// rustfmt moved a long text to the next line.
fn declared_messages(source: &str) -> BTreeSet<(String, String)> {
    source
        .split("pub const ")
        .skip(1)
        .filter_map(|declaration| {
            let (name, value) = declaration.split_once(": &str =")?;
            let text = value.trim_start().strip_prefix('"')?;
            let end = text.find("\";")?;

            Some((
                format!("permissions_{}", name.to_lowercase()),
                text[..end].replace("\\\"", "\"").replace("\\'", "'"),
            ))
        })
        .collect()
}

#[laravel::test]
fn every_message_constant_is_listed_once_under_a_name_with_the_package_prefix() {
    let mut declared = BTreeSet::new();
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
        .into_iter()
        .flatten()
        .flatten()
    {
        declared.extend(declared_messages(
            &std::fs::read_to_string(entry.path()).unwrap_or_default(),
        ));
    }
    let listed: BTreeSet<(String, String)> = MESSAGES
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect();

    assert_eq!(listed.len(), MESSAGES.len());
    assert_eq!(listed, declared);
}

#[laravel::test]
fn a_message_rustfmt_moved_to_the_next_line_is_found_too() {
    let source = r#"
pub const SHORT: &str = "Short.";

pub const A_LONG_ONE: &str =
    "A message long enough that rustfmt moves it below its name, where a scan of single lines missed it.";

pub(crate) const NOT_PUBLIC: &str = "Not listed.";
pub const NUMBER: usize = 7;
"#;

    assert_eq!(
        declared_messages(source),
        BTreeSet::from([
            ("permissions_short".to_owned(), "Short.".to_owned()),
            (
                "permissions_a_long_one".to_owned(),
                "A message long enough that rustfmt moves it below its name, where a scan of single lines missed it."
                    .to_owned()
            ),
        ])
    );
}
