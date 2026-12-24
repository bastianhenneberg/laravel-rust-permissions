//! The messages of the package's own errors, as English sentences.
//!
//! The English text is the key of its translation in `lang`, which the framework looks up with `lang::get!`.

/// The error when a form names a permission the application doesn't declare.
pub const UNDECLARED: &str = "The selected permission does not exist.";

/// The error on `roles` or `permissions` when someone grants a permission they don't hold themselves.
pub const GRANT_EXCEEDS_OWN: &str = "You can only grant what you hold yourself.";

/// The error on `permissions` when someone takes a permission from a role, or deletes a role, while they don't hold
/// what it loses.
///
/// On `switched_off` when a deleted role would lose only permissions of switched-off groups they don't hold.
pub const TAKING_EXCEEDS_OWN: &str = "You can only take away what you hold yourself.";

/// The error when a change would take a kept permission from the person making it.
pub const KEPT_FOR_SELF: &str = "You cannot take this permission from yourself.";

/// The error on `name` when another role already has it, or a name that looks the same, such as "Admin" with a
/// Cyrillic "а".
pub const NAME_TAKEN: &str = "Another role already has this name.";

/// The error on `role` when a [system role](crate::Role::is_system) was to be changed or deleted.
pub const SYSTEM_ROLE_LOCKED: &str = "A system role can't be changed or deleted.";

/// The error on `name` when it contains a control character such as NUL or a format character such as a
/// right-to-left override.
pub const INVISIBLE_CHARACTERS: &str = "The :attribute field can't contain control or invisible characters.";

/// The error on `current_password` when the role routes change what people may do without the password of whoever
/// changes it.
pub const PASSWORD_REQUIRED: &str = "Confirm changes to access with your password.";

/// The error on `roles` when a role to give is gone, deleted after it was loaded.
pub const UNKNOWN_ROLE: &str = "The selected role does not exist.";

/// The error on `permissions` when a request leaves them out where they are needed, or sends `null`.
pub const PERMISSIONS_AS_LIST: &str = "Send the permissions as a list of names, [] for none.";
