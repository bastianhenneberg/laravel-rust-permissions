import { Link, setLayoutProps, usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import { useTranslation } from '../../../i18n';
import { Badge, buttons, PageHeader } from '../../../layout';

interface ListedRole {
    name: string;
    is_system: boolean;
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
            <PageHeader
                title={title}
                actions={
                    <Link href={create} className={buttons.primary}>
                        {t('permissions.roles.new')}
                    </Link>
                }
            />

            {roles.length === 0 ? (
                <p className="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
                    {t('permissions.roles.empty')}
                </p>
            ) : (
                <div className="overflow-x-auto rounded-xl border">
                    <table className="w-full text-sm">
                        <thead>
                            <tr className="border-b">
                                <th className="h-10 px-4 text-left font-medium">{t('permissions.roles.name')}</th>
                                <th className="h-10 px-4 text-right font-medium">
                                    {t('permissions.roles.permissions')}
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {roles.map((role) => (
                                <tr
                                    key={role.href}
                                    className="relative border-b transition-colors last:border-0 hover:bg-muted/50"
                                >
                                    <td className="px-4 py-3">
                                        {/* The link covers the whole row, so any cell opens the role... */}
                                        <div className="flex items-center gap-2">
                                            <Link
                                                href={role.href}
                                                className="font-medium outline-none after:absolute after:inset-0 focus-visible:after:ring-[3px] focus-visible:after:ring-ring/50"
                                            >
                                                {role.name}
                                            </Link>
                                            {role.is_system && <Badge>{t('permissions.roles.system')}</Badge>}
                                        </div>
                                    </td>
                                    <td className="px-4 py-3 text-right whitespace-nowrap text-muted-foreground">
                                        {t(
                                            role.permissions === 1
                                                ? 'permissions.roles.count_one'
                                                : 'permissions.roles.count_other',
                                            { count: role.permissions },
                                        )}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
        </>
    );
}
