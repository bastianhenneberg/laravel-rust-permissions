//! The messages of the package's own errors, each an English sentence with a name to translate it under.

laravel_rust_support::messages! {
    prefix = "permissions_";

    /// The error when a form names a permission the application doesn't declare.
    ///
    /// Translate it under `validation.permissions_undeclared`, its name in [`MESSAGES`], not by this text,
    /// which may change in a patch release.
    UNDECLARED = "The selected permission does not exist.";

    /// The error on `roles` or `permissions` when someone grants a permission they don't hold themselves.
    ///
    /// Translate it under `validation.permissions_grant_exceeds_own`, its name in [`MESSAGES`], not by
    /// this text, which may change in a patch release.
    GRANT_EXCEEDS_OWN = "You can only grant what you hold yourself.";

    /// The error on `permissions` when someone takes a permission from a role, or deletes a role, while they don't hold
    /// what it loses; on `switched_off` when a deleted role would lose only permissions of switched-off groups they
    /// don't hold.
    ///
    /// Translate it under `validation.permissions_taking_exceeds_own`, its name in [`MESSAGES`], not by
    /// this text, which may change in a patch release.
    TAKING_EXCEEDS_OWN = "You can only take away what you hold yourself.";

    /// The error when a change would take a kept permission from the person making it.
    ///
    /// Translate it under `validation.permissions_kept_for_self`, its name in [`MESSAGES`], not by this
    /// text, which may change in a patch release.
    KEPT_FOR_SELF = "You cannot take this permission from yourself.";

    /// The error on `name` when another role already has it, or a name that looks the same, such as "Admin" with a
    /// Cyrillic "а".
    ///
    /// Translate it under `validation.permissions_name_taken`, its name in [`MESSAGES`], not by this text,
    /// which may change in a patch release.
    NAME_TAKEN = "Another role already has this name.";

    /// The error on `role` when a [system role](crate::Role::is_system) was to be changed or deleted.
    ///
    /// Translate it under `validation.permissions_system_role_locked`, its name in [`MESSAGES`], not by
    /// this text, which may change in a patch release.
    SYSTEM_ROLE_LOCKED = "A system role can't be changed or deleted.";

    /// The error on `name` when it contains a control character such as NUL or a format character such as a
    /// right-to-left override.
    ///
    /// Translate it under `validation.permissions_invisible_characters`, its name in [`MESSAGES`], not by
    /// this text, which may change in a patch release.
    INVISIBLE_CHARACTERS = "The :attribute field can't contain control or invisible characters.";

    /// The error on `current_password` when the role routes change what people may do without the password of whoever
    /// changes it.
    ///
    /// Translate it under `validation.permissions_password_required`, its name in [`MESSAGES`], not by
    /// this text, which may change in a patch release.
    PASSWORD_REQUIRED = "Confirm changes to access with your password.";

    /// The error on `roles` when a role to give is gone, deleted after it was loaded.
    ///
    /// Translate it under `validation.permissions_unknown_role`, its name in [`MESSAGES`], not by this
    /// text, which may change in a patch release.
    UNKNOWN_ROLE = "The selected role does not exist.";

    /// The error on `permissions` when a request leaves them out where they are needed, or sends `null`.
    ///
    /// Translate it under `validation.permissions_permissions_as_list`, its name in [`MESSAGES`], not by
    /// this text, which may change in a patch release.
    PERMISSIONS_AS_LIST = "Send the permissions as a list of names, [] for none.";
}
