import { useState } from 'react';

import { useTranslation } from '../i18n';
import { Section } from '../layout';

interface Permission {
    name: string;
    label: string;
}

export interface Access {
    roles: { id: number; name: string; permissions: string[] }[];
    assigned: number[];
    direct: string[];
    groups: { label: string; permissions: Permission[] }[];
}

interface UserAccessProps {
    access: Access;
    errors: Partial<Record<'roles' | 'permissions', string>>;
}

// The roles and direct permissions of one user, as two form sections with fields named roles[] and
// permissions[] for the surrounding form...
export function UserAccess({ access, errors }: UserAccessProps) {
    const t = useTranslation();
    const [assigned, setAssigned] = useState(access.assigned);

    const throughRoles = new Set(
        access.roles.filter((role) => assigned.includes(role.id)).flatMap((role) => role.permissions),
    );

    const toggle = (id: number, checked: boolean) =>
        setAssigned((current) => (checked ? [...current, id] : current.filter((other) => other !== id)));

    return (
        <>
            <Section title={t('permissions.users.roles')} description={t('permissions.users.roles_hint')}>
                {access.roles.length === 0 ? (
                    <p className="text-sm text-muted-foreground">{t('permissions.users.no_roles')}</p>
                ) : (
                    <div className="grid gap-2 sm:grid-cols-2">
                        {access.roles.map((role) => (
                            <label
                                key={role.id}
                                className="flex cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 text-sm hover:bg-accent"
                            >
                                <input
                                    type="checkbox"
                                    name="roles[]"
                                    value={role.id}
                                    checked={assigned.includes(role.id)}
                                    onChange={(event) => toggle(role.id, event.target.checked)}
                                    className="size-4 accent-primary"
                                />
                                {role.name}
                            </label>
                        ))}
                    </div>
                )}
                {errors.roles && (
                    <p role="alert" className="text-sm text-destructive">
                        {errors.roles}
                    </p>
                )}
            </Section>

            <Section title={t('permissions.users.direct')} description={t('permissions.users.direct_hint')}>
                {access.groups.map((group) => (
                    <fieldset key={group.label} className="rounded-xl border p-4">
                        <legend className="px-1 text-sm font-semibold">{t(group.label)}</legend>
                        <div className="grid gap-2 sm:grid-cols-2">
                            {group.permissions.map((permission) => {
                                const inherited = throughRoles.has(permission.name);

                                return (
                                    <label
                                        key={permission.name}
                                        className="flex cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 text-sm hover:bg-accent has-disabled:cursor-default has-disabled:hover:bg-transparent"
                                    >
                                        {/* A new key when a role starts or stops granting it, so the box drops a stale state... */}
                                        <input
                                            key={String(inherited)}
                                            type="checkbox"
                                            name={inherited ? undefined : 'permissions[]'}
                                            value={permission.name}
                                            disabled={inherited}
                                            checked={inherited || undefined}
                                            defaultChecked={access.direct.includes(permission.name)}
                                            className="size-4 accent-primary"
                                        />
                                        <span>
                                            {t(permission.label)}
                                            {inherited && (
                                                <span className="ml-2 text-xs text-muted-foreground">
                                                    {t('permissions.users.through_role')}
                                                </span>
                                            )}
                                        </span>
                                    </label>
                                );
                            })}
                        </div>
                    </fieldset>
                ))}
                {errors.permissions && (
                    <p role="alert" className="text-sm text-destructive">
                        {errors.permissions}
                    </p>
                )}
            </Section>
        </>
    );
}
