import { Head, Link, setLayoutProps, usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import { useTranslation } from '../../../i18n';

interface ListedRole {
    name: string;
    permissions: number;
    href: string;
}

interface IndexProps {
    roles: ListedRole[];
    create: string;
}

export default function Index({ roles, create }: IndexProps) {
    const t = useTranslation();
    const { url } = usePage();
    const title = t('permissions.roles.title');

    useEffect(() => {
        setLayoutProps({ breadcrumbs: [{ title, href: url }] });
    }, [title, url]);

    return (
        <>
            <Head title={title} />
            <div className="flex flex-1 flex-col gap-6 p-4">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="text-xl font-semibold">{title}</h1>
                    <Link
                        href={create}
                        className="inline-flex h-9 items-center rounded-md bg-primary px-4 text-sm font-medium text-primary-foreground shadow-xs transition-colors outline-none hover:bg-primary/90 focus-visible:ring-[3px] focus-visible:ring-ring/50"
                    >
                        {t('permissions.roles.new')}
                    </Link>
                </div>

                {roles.length === 0 ? (
                    <p className="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
                        {t('permissions.roles.empty')}
                    </p>
                ) : (
                    <ul className="divide-y rounded-xl border">
                        {roles.map((role) => (
                            <li key={role.href}>
                                <Link
                                    href={role.href}
                                    className="flex items-center justify-between gap-4 px-4 py-3 transition-colors outline-none hover:bg-accent focus-visible:bg-accent"
                                >
                                    <span className="font-medium">{role.name}</span>
                                    <span className="text-sm text-muted-foreground">
                                        {t(
                                            role.permissions === 1
                                                ? 'permissions.roles.count_one'
                                                : 'permissions.roles.count_other',
                                            {
                                                count: role.permissions,
                                            },
                                        )}
                                    </span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </div>
        </>
    );
}
