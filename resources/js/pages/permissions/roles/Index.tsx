import { Head, Link } from '@inertiajs/react';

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
    return (
        <>
            <Head title="Rollen" />
            <div className="flex flex-1 flex-col gap-6 p-4">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="text-xl font-semibold">Rollen</h1>
                    <Link
                        href={create}
                        className="inline-flex h-9 items-center rounded-md bg-primary px-4 text-sm font-medium text-primary-foreground shadow-xs transition-colors outline-none hover:bg-primary/90 focus-visible:ring-[3px] focus-visible:ring-ring/50"
                    >
                        Neue Rolle
                    </Link>
                </div>

                {roles.length === 0 ? (
                    <p className="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
                        Noch keine Rollen. Eine Rolle bündelt Rechte, die Benutzer dann gemeinsam bekommen.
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
                                        {role.permissions === 1 ? '1 Recht' : `${role.permissions} Rechte`}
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
