//! The package's messages, listed once for the application's translations.

use laravel_rust_permissions::{
    GRANT_EXCEEDS_OWN, INVISIBLE_CHARACTERS, KEPT_FOR_SELF, MESSAGES, NAME_TAKEN, PASSWORD_REQUIRED,
    PERMISSIONS_AS_LIST, SYSTEM_ROLE_LOCKED, TAKING_EXCEEDS_OWN, UNDECLARED, UNKNOWN_ROLE,
};

// The names are what an application translates under: renaming one loses its translation, so they are spelled out.
#[laravel::test]
fn every_message_is_listed_under_the_name_applications_translate_it_by() {
    assert_eq!(
        MESSAGES,
        [
            ("permissions_undeclared", UNDECLARED),
            ("permissions_grant_exceeds_own", GRANT_EXCEEDS_OWN),
            ("permissions_taking_exceeds_own", TAKING_EXCEEDS_OWN),
            ("permissions_kept_for_self", KEPT_FOR_SELF),
            ("permissions_name_taken", NAME_TAKEN),
            ("permissions_system_role_locked", SYSTEM_ROLE_LOCKED),
            ("permissions_invisible_characters", INVISIBLE_CHARACTERS),
            ("permissions_password_required", PASSWORD_REQUIRED),
            ("permissions_unknown_role", UNKNOWN_ROLE),
            ("permissions_permissions_as_list", PERMISSIONS_AS_LIST),
        ]
    );
}
