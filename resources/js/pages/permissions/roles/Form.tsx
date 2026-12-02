import { Form as InertiaForm, Head, Link, router, setLayoutProps, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { useTranslation } from '../../../i18n';

interface Permission {
    name: string;
    label: string;
}

interface PermissionGroup {
    label: string;
    permissions: Permission[];
}

interface FormProps {
    role: { id: number; name: string } | null;
    granted: string[];
    groups: PermissionGroup[];
    action: string;
    back: string;
}

const button =
    'inline-flex h-9 items-center justify-center rounded-md px-4 text-sm font-medium transition-colors outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50';

export default function Form({ role, granted, groups, action, back }: FormProps) {
    const t = useTranslation();
    const title = role ? t('permissions.roles.edit', { name: role.name }) : t('permissions.roles.new');
    const page = usePage<{ errors: Partial<Record<string, string>> }>();
    const roles = t('permissions.roles.title');
    const deleteError = page.props.errors.permissions;

    useEffect(() => {
        setLayoutProps({
            breadcrumbs: [
                { title: roles, href: back },
                { title, href: page.url },
            ],
        });
    }, [roles, back, title, page.url]);

    return (
        <>
            <Head title={title} />
            <div className="flex flex-1 flex-col gap-6 p-4">
                <h1 className="text-xl font-semibold">{title}</h1>

                <InertiaForm action={action} method={role ? 'put' : 'post'} className="flex max-w-2xl flex-col gap-6">
                    {({ errors, processing }) => (
                        <>
                            <div className="grid gap-2">
                                <label htmlFor="name" className="text-sm font-medium">
                                    {t('permissions.roles.name')}
                                </label>
                                <input
                                    id="name"
                                    name="name"
                                    required
                                    autoFocus={!role}
                                    defaultValue={role?.name}
                                    aria-invalid={errors.name ? true : undefined}
                                    className="h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-invalid:border-destructive dark:bg-input/30"
                                />
                                {errors.name && <p className="text-sm text-destructive">{errors.name}</p>}
                            </div>

                            <div className="grid gap-4">
                                <h2 className="text-sm font-medium">{t('permissions.roles.permissions')}</h2>
                                {groups.map((group) => (
                                    <fieldset key={group.label} className="rounded-xl border p-4">
                                        <legend className="px-1 text-sm font-semibold">{t(group.label)}</legend>
                                        <div className="grid gap-2 sm:grid-cols-2">
                                            {group.permissions.map((permission) => (
                                                <label
                                                    key={permission.name}
                                                    className="flex cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 text-sm hover:bg-accent"
                                                >
                                                    <input
                                                        type="checkbox"
                                                        name="permissions[]"
                                                        value={permission.name}
                                                        defaultChecked={granted.includes(permission.name)}
                                                        className="size-4 accent-primary"
                                                    />
                                                    {t(permission.label)}
                                                </label>
                                            ))}
                                        </div>
                                    </fieldset>
                                ))}
                                {/* Deleting goes past the form, so its error arrives only with the page... */}
                                {(errors.permissions ?? deleteError) && (
                                    <p className="text-sm text-destructive">{errors.permissions ?? deleteError}</p>
                                )}
                            </div>

                            <div className="flex flex-wrap items-center gap-3">
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className={`${button} bg-primary text-primary-foreground shadow-xs hover:bg-primary/90`}
                                >
                                    {t('permissions.roles.save')}
                                </button>
                                <Link href={back} className={`${button} border shadow-xs hover:bg-accent`}>
                                    {t('permissions.roles.cancel')}
                                </Link>
                                {role && <DeleteRole action={action} />}
                            </div>
                        </>
                    )}
                </InertiaForm>
            </div>
        </>
    );
}

// A second click confirms, so no browser dialog interrupts the page...
function DeleteRole({ action }: { action: string }) {
    const t = useTranslation();
    const [asking, setAsking] = useState(false);

    return (
        <button
            type="button"
            onClick={() => (asking ? router.delete(action) : setAsking(true))}
            onBlur={() => setAsking(false)}
            className={`${button} ml-auto text-destructive hover:bg-destructive/10`}
        >
            {asking ? t('permissions.roles.confirm_delete') : t('permissions.roles.delete')}
        </button>
    );
}
