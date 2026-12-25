# The README's examples, compiled

The README shows each example as you would write it. Here each one has what it needs around it to compile, in lines
starting with `#` that rustdoc hides: `cargo test --doc --features ui` compiles them, and `tests/readme.rs` checks that
both READMEs show the same code as these, the German one with its comments translated. The guide's examples, in
`docs/guide.md`, are compiled as part of the crate's documentation.

## Example 1 – Quick start

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# mod contacts { pub async fn index() -> &'static str { "" } }
# async fn example(user: User) -> laravel::Result<()> {
use laravel_rust_permissions::{HasPermissions, Permission, RequirePermission, text};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", text!("View contacts"));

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

## Example 2 – Quick start: the provider

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# impl laravel_rust_permissions::RoleManager for User {
#     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
# }
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", laravel_rust_permissions::text!("View contacts"));
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new(
#         "crm.contacts.delete",
#         laravel_rust_permissions::text!("Delete contacts"),
#     );
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("admin.roles.manage", laravel_rust_permissions::text!("Manage roles"));
# struct CurrentPassword;
# impl laravel_rust_permissions::PasswordConfirmation for CurrentPassword {
#     async fn confirm(&self, _: &laravel::http::Request, _: &laravel::hash::Password) -> laravel::Result<()> { Ok(()) }
# }
# use laravel::Application;
# async fn example() -> laravel::Result<()> {
use laravel_rust_permissions::{Catalog, PermissionGroup, PermissionsServiceProvider, text};

Application::configure()
    .with_providers(|providers| {
        providers.add(
            PermissionsServiceProvider::new::<User>(Catalog::new([
                PermissionGroup::new(text!("CRM"), &[VIEW_CONTACTS, DELETE_CONTACTS]),
                PermissionGroup::new(text!("Administration"), &[MANAGE_ROLES]),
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
