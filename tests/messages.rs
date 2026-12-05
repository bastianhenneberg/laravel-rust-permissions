//! The package's messages, listed once for the application's translations.

use std::collections::BTreeSet;

use laravel_rust_permissions::MESSAGES;

#[laravel::test]
fn every_message_constant_is_listed_once_under_a_name_with_the_package_prefix() {
    let mut declared = BTreeSet::new();
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let source = std::fs::read_to_string(entry.path()).unwrap_or_default();
        for line in source.lines() {
            if let Some(rest) = line.strip_prefix("pub const ")
                && let Some((name, text)) = rest.split_once(": &str = \"")
            {
                declared.insert((
                    format!("permissions_{}", name.to_lowercase()),
                    text.trim_end_matches("\";").to_owned(),
                ));
            }
        }
    }
    let listed: BTreeSet<(String, String)> = MESSAGES
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect();

    assert_eq!(listed.len(), MESSAGES.len());
    assert_eq!(listed, declared);
}
