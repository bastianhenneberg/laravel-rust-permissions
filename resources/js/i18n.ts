import { usePage } from '@inertiajs/react';

type Translations = { [key: string]: string | Translations };

// The package's own wording. An application overrides any of it under the same key in the
// translations it shares with every page, and labels of its own permissions are looked up there...
export const messages: Record<string, Record<string, string>> = {
    en: {
        'permissions.roles.title': 'Roles',
        'permissions.roles.new': 'New role',
        'permissions.roles.edit': 'Role “:name”',
        'permissions.roles.empty': 'No roles yet. A role bundles permissions that users then receive together.',
        'permissions.roles.count_one': '1 permission',
        'permissions.roles.count_other': ':count permissions',
        'permissions.roles.name': 'Name',
        'permissions.roles.permissions': 'Permissions',
        'permissions.roles.save': 'Save',
        'permissions.roles.cancel': 'Cancel',
        'permissions.roles.delete': 'Delete role',
        'permissions.roles.confirm_delete': 'Really delete?',
        'permissions.roles.created': 'Role created.',
        'permissions.roles.saved': 'Role saved.',
        'permissions.roles.deleted': 'Role deleted.',
        'permissions.users.roles': 'Roles',
        'permissions.users.no_roles': 'There are no roles yet.',
        'permissions.users.direct': 'Additional permissions',
        'permissions.users.direct_hint': 'Given to this user only, on top of their roles.',
        'permissions.users.through_role': 'through a role',
    },
    de: {
        'permissions.roles.title': 'Rollen',
        'permissions.roles.new': 'Neue Rolle',
        'permissions.roles.edit': 'Rolle „:name“',
        'permissions.roles.empty':
            'Noch keine Rollen. Eine Rolle bündelt Rechte, die Benutzer dann gemeinsam bekommen.',
        'permissions.roles.count_one': '1 Recht',
        'permissions.roles.count_other': ':count Rechte',
        'permissions.roles.name': 'Name',
        'permissions.roles.permissions': 'Rechte',
        'permissions.roles.save': 'Speichern',
        'permissions.roles.cancel': 'Abbrechen',
        'permissions.roles.delete': 'Rolle löschen',
        'permissions.roles.confirm_delete': 'Wirklich löschen?',
        'permissions.roles.created': 'Rolle angelegt.',
        'permissions.roles.saved': 'Rolle gespeichert.',
        'permissions.roles.deleted': 'Rolle gelöscht.',
        'permissions.users.roles': 'Rollen',
        'permissions.users.no_roles': 'Es gibt noch keine Rollen.',
        'permissions.users.direct': 'Zusätzliche Rechte',
        'permissions.users.direct_hint': 'Nur für diesen Benutzer, zusätzlich zu seinen Rollen.',
        'permissions.users.through_role': 'über Rolle',
    },
};

function shared(translations: Translations | undefined, key: string): string | undefined {
    let found: string | Translations | undefined = translations;

    for (const segment of key.split('.')) {
        found = typeof found === 'object' ? found[segment] : undefined;
    }

    return typeof found === 'string' ? found : undefined;
}

export function useTranslation() {
    const { locale, translations } = usePage<{ locale?: string; translations?: Translations }>().props;
    const language = locale?.split('-')[0] ?? 'en';

    return (key: string, replace: Record<string, string | number> = {}) => {
        const text = shared(translations, key) ?? messages[language]?.[key] ?? messages.en[key] ?? key;

        return Object.entries(replace).reduce(
            (result, [name, value]) => result.replaceAll(`:${name}`, String(value)),
            text,
        );
    };
}
