import { Link, setLayoutProps, usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import { useTranslation } from '../../../i18n';
import { useComponents } from '../../../ui';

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
    const { t } = useTranslation();
    const { PageHeader, Button, Badge, Table, TableHeader, TableBody, TableRow, TableHead, TableCell } =
        useComponents();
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
                    <Button asChild>
                        <Link href={create}>{t('permissions.roles.new')}</Link>
                    </Button>
                }
            />

            {roles.length === 0 ? (
                <p className="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
                    {t('permissions.roles.empty')}
                </p>
            ) : (
                <div className="rounded-xl border">
                    <Table>
                        <TableHeader>
                            <TableRow className="hover:bg-transparent">
                                <TableHead className="px-4">{t('permissions.roles.name')}</TableHead>
                                <TableHead className="px-4 text-right">{t('permissions.roles.permissions')}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {roles.map((role) => (
                                <TableRow key={role.href} className="relative">
                                    <TableCell className="px-4 py-3">
                                        {/* The link covers the whole row, so any cell opens the role... */}
                                        <div className="flex items-center gap-2">
                                            <Link
                                                href={role.href}
                                                className="font-medium outline-none after:absolute after:inset-0 focus-visible:after:ring-[3px] focus-visible:after:ring-ring/50"
                                            >
                                                {role.name}
                                            </Link>
                                            {role.is_system && (
                                                <Badge variant="secondary">{t('permissions.roles.system')}</Badge>
                                            )}
                                        </div>
                                    </TableCell>
                                    <TableCell className="px-4 py-3 text-right text-muted-foreground">
                                        {t(
                                            role.permissions === 1
                                                ? 'permissions.roles.count_one'
                                                : 'permissions.roles.count_other',
                                            { count: role.permissions },
                                        )}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </>
    );
}
