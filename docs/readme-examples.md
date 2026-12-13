# The README's examples, compiled

The README shows each example as you would write it. Here each one, under the README's section it stands in, has
what it needs around it to compile, in lines starting with `#` that rustdoc hides: `cargo test --doc --features ui`
compiles them, and `tests/readme.rs` checks that both READMEs show the same code as these, the German one with its
comments translated.

## Example 1 – the introduction

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# mod contacts { pub async fn index() -> &'static str { "" } }
# async fn example(user: User) -> laravel::Result<()> {
use laravel_rust_permissions::{HasPermissions, Permission, RequirePermission};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", "View contacts");

# laravel::Application::configure().with_routing(|routing, _| {
#     routing.web(|route| {
route.get("/contacts", contacts::index).middleware(RequirePermission::<User>::new(VIEW_CONTACTS));
#     });
# });

if user.has_permission(&VIEW_CONTACTS).await? {
    // ...
}
# Ok(())
# }
# fn main() {}
```

## Example 2 – Register the provider

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# impl laravel_rust_permissions::RoleManager for User {
#     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
# }
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.delete", "Delete contacts");
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
# struct CurrentPassword;
# impl laravel_rust_permissions::PasswordConfirmation for CurrentPassword {
#     async fn confirm(&self, _: &laravel::http::Request, _: &laravel::hash::Password) -> laravel::Result<()> { Ok(()) }
# }
# use laravel::Application;
# async fn example() -> laravel::Result<()> {
use laravel_rust_permissions::{Catalog, PermissionGroup, PermissionsServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(
            PermissionsServiceProvider::new::<User>(Catalog::new([
                PermissionGroup::new("CRM", &[VIEW_CONTACTS, DELETE_CONTACTS]),
                PermissionGroup::new("Administration", &[MANAGE_ROLES]),
            ]))
            .keep_for_self([MANAGE_ROLES])
            .confirm_passwords_with(CurrentPassword),
        );
    })
# ;
# Ok(())
# }
# fn main() {}
```

## Example 3 – Register the provider

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
use laravel::OrAbort;
use laravel::hash::{self, Password};
use laravel::http::Request;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use laravel_rust_permissions::PasswordConfirmation;

struct CurrentPassword;

impl PasswordConfirmation for CurrentPassword {
    async fn confirm(&self, request: &Request, password: &Password) -> laravel::Result<()> {
        let user = request.user::<User>().await?.or_abort(401)?;
        let (key, limit) = (format!("current-password:{}", user.id), Limit::per_minute(5));

        // Counted before the slow check, so that guesses sent at once can't all slip through.
        rate_limit::attempt(&key, limit).await??;
        if !hash::check(password, &user.password).await {
            invalid!(current_password => "The password is incorrect.");
        }

        rate_limit::clear(&key).await
    }
}
# fn main() {}
```

## Example 4 – Migrate

```rust,no_run
// database/migrations/2026_01_01_000000_create_features_table.rs
laravel::feature::table!();
```

## Example 5 – Connect users

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
use laravel_rust_permissions::HasPermissions;

impl HasPermissions for User {
    fn permission_holder_id(&self) -> i64 {
        self.id
    }
}
# fn main() {}
```

## Example 6 – Connect users

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
    fn is_super_admin(&self) -> bool {
        self.is_super_admin
    }
# }
# fn main() {}
```

## Example 7 – What only your application knows

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
# use laravel_rust_permissions::HasPermissions;
use laravel_rust_permissions::RoleManager;

impl RoleManager for User {
    async fn may_manage_roles(&self) -> laravel::Result<bool> {
        self.has_permission(&MANAGE_ROLES).await
    }
}

# fn main() {
# laravel::Application::configure().with_routing(|routing, _| {
routing.web(|route| {
    route.prefix("/admin").group(laravel_rust_permissions::routes::<User>);
});
# });
# }
```

## Example 8 – Switch it on

```rust,no_run
# async fn example() -> laravel::Result<()> {
laravel::feature::deactivate(laravel_rust_permissions::administration).await?;
# Ok(())
# }
# fn main() {}
```

## Example 9 – Pages

```rust,no_run
#[test]
fn the_pages_of_the_packages_are_current() {
    laravel_rust_permissions::assert_ui_current("resources/js");
}
```

## Example 10 – Checking permissions

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.delete", "Delete contacts");
# use laravel_rust_permissions::HasPermissions;
# async fn example(user: User) -> laravel::Result<()> {
user.has_permission(&VIEW_CONTACTS).await?;
user.has_any_permission(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
user.has_all_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
user.permissions().await?;  // everything they hold, sorted by name
# Ok(())
# }
# fn main() {}
```

## Example 11 – Checking permissions

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
# use laravel::prelude::*;
# async fn example(request: laravel::http::Request, user: User) -> laravel::Result<()> {
request.authorize::<User, _, _>(VIEW_CONTACTS, ()).await?;  // 403 for a guest or without the permission
request.can::<User, _, _>(VIEW_CONTACTS, ()).await?;
user.can(VIEW_CONTACTS, ()).await?;
# Ok(())
# }
# fn main() {}
```

## Example 12 – Giving and taking

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
# use laravel_rust_permissions::{HasPermissions, Role};
# async fn example(user: User, sales: Role, support: Role, role: Role) -> laravel::Result<()> {
user.assign_role(&sales).await?;
user.remove_role(&sales).await?;
user.sync_roles(&[sales, support]).await?;
user.give_permission(&VIEW_CONTACTS).await?;
user.revoke_permission(&VIEW_CONTACTS).await?;
role.sync_permissions(&[VIEW_CONTACTS]).await?;
# Ok(())
# }
# fn main() {}
```

## Example 13 – Giving and taking

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# use laravel::db;
# use laravel_rust_permissions::{HasPermissions, Permission, Role, ensure_may_grant_to};
# async fn example(me: User, user: User, roles: Vec<Role>, permissions: Vec<Permission>) -> laravel::Result<()> {
db::transaction(async |_| {
    ensure_may_grant_to(&me, &user, &roles, &permissions).await?;
    user.sync_roles(&roles).await?;
    user.sync_permissions(&permissions).await
})
.await?;
# Ok(())
# }
# fn main() {}
```

## Example 14 – Events

```rust,no_run
use laravel::event::{Event, listener};
use laravel_rust_permissions::events::RoleUpdated;

#[listener(at_dispatch)]
pub async fn note_role_change(event: Event<RoleUpdated>) -> laravel::Result<()> {
    tracing::info!(role = event.role_id, from = %event.before.name, to = %event.after.name, "role changed");
    Ok(())
}
# fn main() {}
```

## Example 15 – Without Inertia

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::view::{View, data, view};
use laravel_rust_permissions::{Role, RoleInput};

pub async fn index() -> laravel::Result<View> {
    let roles = Role::query().order_by(Role::name.asc()).get().await?;

    Ok(view("roles.index", data! { roles }))
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<RoleInput>) -> laravel::Result<Redirect> {
    let me = auth.user().await?.or_abort(401)?;
    // As whoever is signed in: a permission they don't hold is an error on the field.
    Role::create_as(&me, input).await?;

    Ok(Redirect::to("/team/roles"))
}
# fn main() {}
```

## Example 16 – TypeScript

```rust,no_run
use laravel_rust_permissions::Access;
use laravel_rust_wayfinder::Page;

#[derive(Page)]
#[page("users/Form")]
struct Form {
    access: Access,
    action: String,
}
# fn main() {}
```

## Example 17 – From 0.3 to 0.4

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
# use laravel_rust_permissions::{HasPermissions, RoleManager};
impl RoleManager for User {
    async fn may_manage_roles(&self) -> laravel::Result<bool> {
        self.has_permission(&MANAGE_ROLES).await
    }
}
# fn main() {}
```
