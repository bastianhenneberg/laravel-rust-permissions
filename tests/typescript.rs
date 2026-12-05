//! With the `typescript` feature: the TypeScript ts-rs writes for the types pages show, compared with
//! `tests/fixtures/typescript.ts`, and checked against what serde sends. Run with `PERMISSIONS_BLESS=1` to rewrite the
//! fixture after an intended change.
#![cfg(feature = "typescript")]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_permissions::roles::{RoleDirection, RoleSort};
use laravel_rust_permissions::{Access, PermissionGroup, Role};
use serde::Serialize;
use ts_rs::{Config, TS, TypeVisitor};

/// Every named type a type uses, by its TypeScript name, as laravel-rust-wayfinder collects them.
struct Declarations {
    config: Config,
    found: BTreeMap<String, String>,
}

impl TypeVisitor for Declarations {
    fn visit<T: TS + ?Sized + 'static>(&mut self) {
        if T::output_path().is_none() {
            return;
        }
        let declaration = format!("{}export {}", T::docs().unwrap_or_default(), T::decl(&self.config));
        if self.found.insert(T::ident(&self.config), declaration).is_none() {
            T::visit_dependencies(self);
        }
    }
}

fn declarations() -> Declarations {
    let mut declarations = Declarations {
        config: Config::new().with_large_int("number"),
        found: BTreeMap::new(),
    };
    declarations.visit::<Access>();
    declarations.visit::<PermissionGroup>();
    declarations.visit::<Role>();
    declarations.visit::<RoleSort>();
    declarations.visit::<RoleDirection>();
    declarations
}

#[test]
fn the_typescript_of_the_types_pages_show_stays_as_it_was() {
    let written: String = declarations()
        .found
        .into_values()
        .map(|declaration| declaration + "\n\n")
        .collect();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript.ts");
    if std::env::var_os("PERMISSIONS_BLESS").is_some() {
        fs::write(&fixture, &written).unwrap();
    }

    assert_eq!(
        written,
        fs::read_to_string(&fixture).unwrap(),
        "run with PERMISSIONS_BLESS=1"
    );
}

#[test]
fn typescript_knows_the_types_by_these_names() {
    let names: Vec<String> = declarations().found.into_keys().collect();

    assert_eq!(
        names,
        [
            "AccessRole",
            "Permission",
            "PermissionGroup",
            "Role",
            "RoleDirection",
            "RoleSort",
            "UserAccess"
        ]
    );
}

/// `declaration` without its documentation comments.
fn without_comments(declaration: &str) -> String {
    let mut rest = declaration;
    let mut kept = String::new();
    while let Some((before, after)) = rest.split_once("/**") {
        kept.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, after)| after);
    }
    kept + rest
}

/// Every field serde sends is declared, and every declared field that isn't optional is sent.
fn assert_declares_what_serde_sends<T: Serialize + TS>(value: &T) {
    let sent = json!(value);
    let sent: Vec<&String> = sent.as_object().into_iter().flat_map(|fields| fields.keys()).collect();
    let declaration = without_comments(&T::decl(&Config::new()));
    let fields = declaration.split_once('{').map_or("", |(_, fields)| fields);
    let declared: Vec<&str> = fields
        .split(',')
        .filter_map(|field| field.trim().split_once(": "))
        .map(|(name, _)| name)
        .collect();
    for field in &sent {
        assert!(
            declared.contains(&field.as_str()) || declared.contains(&format!("{field}?").as_str()),
            "{field} is sent but missing in {declaration}"
        );
    }
    for name in declared {
        assert!(
            name.ends_with('?') || sent.iter().any(|field| *field == name),
            "{name} is declared but not sent: {declaration}"
        );
    }
}

#[laravel::test(app = common::create)]
async fn the_typescript_names_the_fields_serde_sends(_app: Application) -> laravel::Result<()> {
    let bob = User::named("Bob").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    assert_declares_what_serde_sends(&Access::of(Some(&bob), &common::catalog()).await?);
    assert_declares_what_serde_sends(&sales);
    let catalog = common::catalog();
    let group = catalog.groups().first().or_abort(500)?;
    assert_declares_what_serde_sends(group);
    assert_declares_what_serde_sends(group.permissions().first().or_abort(500)?);

    Ok(())
}
