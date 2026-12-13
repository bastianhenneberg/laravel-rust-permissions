// The user of `user.rs`, holding permissions.
include!("user.rs");

impl laravel_rust_permissions::HasPermissions for User {
    fn permission_holder_id(&self) -> i64 { self.id }
}
