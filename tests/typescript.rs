//! With the `typescript` feature: the TypeScript ts-rs writes for the types pages show, compared with
//! `tests/fixtures/typescript.ts`, and checked against what serde sends. Run with `PERMISSIONS_BLESS=1` to rewrite the
//! fixture after an intended change.
#![cfg(feature = "typescript")]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::User;
use laravel::testing::prelude::*;
use laravel_rust_permissions::roles::{RoleDirection, RoleSort};
use laravel_rust_permissions::{Access, PermissionGroup, Role};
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

#[laravel::test(app = common::create)]
async fn the_typescript_of_access_names_the_fields_serde_sends(_app: Application) -> laravel::Result<()> {
    let bob = User::named("Bob").await?;
    let access = json!(Access::of(Some(&bob), &common::catalog()).await?);
    let declaration = Access::decl(&Config::new());

    let mut sent: Vec<&String> = access
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.keys())
        .collect();
    sent.sort();
    assert_eq!(sent, ["assigned", "direct", "groups", "roles"]);
    for field in sent {
        assert!(
            declaration.contains(&format!("{field}: ")),
            "{field} is missing in {declaration}"
        );
    }

    Ok(())
}
