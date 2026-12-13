export type AccessRole = { id: number, name: string, permissions: Array<string>, };

/**
 * A permission as declared in code, such as `crm.contacts.view`. Two permissions with the same name are the same
 * permission, whatever their labels; they sort by name.
 */
export type Permission = { name: string, label: string, };

/**
 * Permissions that belong together, usually those of one module.
 */
export type PermissionGroup = { label: string, permissions: Array<Permission>, };

/**
 * A named bundle of permissions, such as "Sales", that users are given.
 */
export type Role = { 
/**
 * The role's key.
 */
id: number, 
/**
 * The unique name people see.
 */
name: string, 
/**
 * A system role, such as an application's "Administrator", grants every permission of the
 * [`Catalog`](crate::Catalog), read from the code on each request, so permissions of new modules
 * come with it. The role pages show it locked: it can't be renamed, changed or deleted there,
 * but is given to users like any other. Only the application marks a role as a system role,
 * when it creates it; its own permission entries are ignored.
 */
is_system: boolean, 
/**
 * When the role was created.
 */
created_at: string, 
/**
 * When the role last changed.
 */
updated_at: string, };

/**
 * Which way the role list runs, as `direction` in the URL.
 */
export type RoleDirection = "asc" | "desc";

/**
 * What the role list sorts by, as `sort` in the URL.
 */
export type RoleSort = "name" | "permissions";

/**
 * What the form for one user's roles and direct permissions needs, ready to pass as a page prop.
 */
export type UserAccess = { roles: Array<AccessRole>, assigned: Array<number>, direct: Array<string>, switched_off: Array<Permission>, groups: Array<PermissionGroup>, };

