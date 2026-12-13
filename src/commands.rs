//! Console commands, so roles can be looked after without any page: in a deployment script, or before the first
//! user who may manage roles exists. They run as the operator, who may grant anything.

use laravel::console::{Console, command};
use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::validation::Validate;

use crate::actor::Actor;
use crate::roles::{RoleDirection, RoleSort, listed};
use crate::{Catalog, HasPermissions, Permission, Role, RoleInput};

/// Proof that a change comes from the console, the only place that makes an [`Actor::Operator`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct AtTheConsole(());

const OPERATOR: Actor = Actor::Operator(AtTheConsole(()));

/// A user of the application, by the key its tables store.
struct UserKey(i64);

impl UserKey {
    /// The user with this id, so a mistyped id names itself instead of failing on the database's foreign key.
    async fn existing(id: i64) -> laravel::Result<Self> {
        if !db::table("users").filter(col("id").eq(id)).exists().await? {
            return Err(laravel::Error::msg(format!("No user has the id {id}.")));
        }

        Ok(Self(id))
    }
}

impl HasPermissions for UserKey {
    fn permission_holder_id(&self) -> i64 {
        self.0
    }
}

async fn role_named(name: &str) -> laravel::Result<Role> {
    Role::query().filter(Role::name.eq(name)).first_or_fail().await
}

/// List every role with how many permissions it grants, and how many of switched-off groups it stores beside them.
#[command("permissions:roles")]
pub async fn roles(console: &mut Console, catalog: Inject<Catalog>) -> laravel::Result<()> {
    let roles = listed(&catalog, RoleSort::Name, RoleDirection::Asc).await?;

    console.table(
        ["Role", "Permissions", "Switched off", "System role"],
        roles.iter().map(|role| {
            [
                role.name.clone(),
                role.permissions.to_string(),
                role.switched_off.to_string(),
                if role.is_system { "yes" } else { "no" }.to_owned(),
            ]
        }),
    );

    Ok(())
}

/// Create a role that grants these permissions.
#[command("permissions:create-role")]
pub async fn create_role(
    /// The role's name, unique among roles.
    name: String,
    /// The names of the permissions it grants, such as `crm.contacts.view`.
    permissions: Vec<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let input = RoleInput { name, permissions };
    input.validate().await?;
    let role = Role::create_for(OPERATOR, input).await?;

    console.success(format!("Role `{}` created.", role.name));

    Ok(())
}

/// Delete a role; whoever held it loses what it granted.
#[command("permissions:delete-role")]
pub async fn delete_role(
    /// The role's name.
    name: String,
    console: &mut Console,
) -> laravel::Result<()> {
    role_named(&name).await?.delete_for(OPERATOR, async |_| Ok(())).await?;

    console.success(format!("Role `{name}` deleted."));

    Ok(())
}

/// Give a user a role.
#[command("permissions:assign-role")]
pub async fn assign_role(
    /// The user's id.
    user: i64,
    /// The role's name.
    role: String,
    console: &mut Console,
) -> laravel::Result<()> {
    UserKey::existing(user)
        .await?
        .assign_role(&role_named(&role).await?)
        .await?;

    console.success(format!("User {user} has the role `{role}`."));

    Ok(())
}

/// Take a role from a user.
#[command("permissions:remove-role")]
pub async fn remove_role(
    /// The user's id.
    user: i64,
    /// The role's name.
    role: String,
    console: &mut Console,
) -> laravel::Result<()> {
    UserKey::existing(user)
        .await?
        .remove_role(&role_named(&role).await?)
        .await?;

    console.success(format!("User {user} no longer has the role `{role}`."));

    Ok(())
}

/// Show a user's roles, the permissions given to them directly, and everything they hold.
#[command("permissions:show")]
pub async fn show(
    /// The user's id.
    user: i64,
    console: &mut Console,
) -> laravel::Result<()> {
    let holder = UserKey::existing(user).await?;
    let roles: Vec<String> = holder.roles().await?.into_iter().map(|role| role.name).collect();
    let direct: Vec<&str> = holder
        .direct_permissions()
        .await?
        .iter()
        .map(Permission::name)
        .collect();
    let held: Vec<&str> = holder.permissions().await?.iter().map(Permission::name).collect();

    console.table(
        ["", ""],
        [
            ["Roles".to_owned(), roles.join(", ")],
            ["Direct permissions".to_owned(), direct.join(", ")],
            ["Holds".to_owned(), held.join(", ")],
        ],
    );

    Ok(())
}
