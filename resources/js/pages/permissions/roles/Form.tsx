import { Form as InertiaForm, Link, router, setLayoutProps, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { LockedAlert } from '../../../alert';
import { useTranslation } from '../../../i18n';
import { Badge, buttons, Checkbox, Footer, PageHeader, Section } from '../../../layout';

interface Permission {
    name: string;
    label: string;
}

interface PermissionGroup {
    label: string;
    permissions: Permission[];
}

interface FormProps {
    role: { id: number; name: string; is_system: boolean } | null;
    granted: string[];
    groups: PermissionGroup[];
    action: string;
    back: string;
}

export default function Form({ role, granted, groups, action, back }: FormProps) {
    const t = useTranslation();
    const title = role ? t('permissions.roles.edit', { name: role.name }) : t('permissions.roles.new');
    const page = usePage<{ errors: Partial<Record<string, string>> }>();
    const roles = t('permissions.roles.title');
    const deleteError = page.props.errors.permissions;
    const locked = role?.is_system ?? false;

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
            <PageHeader title={title} actions={locked && <Badge>{t('permissions.roles.system')}</Badge>} />

            {locked && <LockedAlert>{t('permissions.roles.system_hint')}</LockedAlert>}

            <InertiaForm action={action} method={role ? 'put' : 'post'} className="flex flex-col gap-8">
                {({ errors, processing }) => (
                    <>
                        <Section
                            title={t('permissions.roles.details')}
                            description={t('permissions.roles.details_hint')}
                        >
                            <div className="flex flex-col gap-3">
                                <label htmlFor="name" className="text-sm leading-snug font-medium">
                                    {t('permissions.roles.name')}
                                </label>
                                <input
                                    id="name"
                                    name="name"
                                    required
                                    disabled={locked}
                                    autoFocus={!role}
                                    defaultValue={role?.name}
                                    aria-invalid={errors.name ? true : undefined}
                                    className="h-9 w-full min-w-0 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-destructive dark:bg-input/30"
                                />
                                {errors.name && (
                                    <p role="alert" className="text-sm text-destructive">
                                        {errors.name}
                                    </p>
                                )}
                            </div>
                        </Section>

                        <Section
                            title={t('permissions.roles.permissions')}
                            description={t('permissions.roles.permissions_hint')}
                        >
                            {groups.map((group) => (
                                <fieldset key={group.label} className="rounded-xl border p-4">
                                    <legend className="px-1 text-sm font-semibold">{t(group.label)}</legend>
                                    <div className="grid gap-2 sm:grid-cols-2">
                                        {group.permissions.map((permission) => (
                                            <label
                                                key={permission.name}
                                                className="flex cursor-pointer items-center gap-3 -mx-2 rounded-md px-2 py-1.5 text-sm hover:bg-accent"
                                            >
                                                <Checkbox
                                                    name="permissions[]"
                                                    value={permission.name}
                                                    defaultChecked={granted.includes(permission.name)}
                                                    disabled={locked}
                                                />
                                                {t(permission.label)}
                                            </label>
                                        ))}
                                    </div>
                                </fieldset>
                            ))}
                            {/* Deleting goes past the form, so its error arrives only with the page... */}
                            {(errors.permissions ?? deleteError) && (
                                <p role="alert" className="text-sm text-destructive">
                                    {errors.permissions ?? deleteError}
                                </p>
                            )}
                        </Section>

                        <Footer>
                            {locked ? (
                                <Link href={back} className={buttons.outline}>
                                    {t('permissions.roles.back')}
                                </Link>
                            ) : (
                                <>
                                    {role && <DeleteRole action={action} />}
                                    <Link href={back} className={buttons.outline}>
                                        {t('permissions.roles.cancel')}
                                    </Link>
                                    <button type="submit" disabled={processing} className={buttons.primary}>
                                        {t('permissions.roles.save')}
                                    </button>
                                </>
                            )}
                        </Footer>
                    </>
                )}
            </InertiaForm>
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
            className={`${buttons.danger} mr-auto`}
        >
            {asking ? t('permissions.roles.confirm_delete') : t('permissions.roles.delete')}
        </button>
    );
}
