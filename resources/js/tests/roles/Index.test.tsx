import { usePage } from '@inertiajs/react';
import { render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vite-plus/test';

import { type PermissionsRoleRow } from '@/wayfinder/pages';

import { type MessageKey, messages } from '../../vendor/permissions/i18n';
import Index from '../../pages/vendor/permissions/roles/Index';
import { Ui } from '../ui';

describe.each(['de', 'en'])('roles/Index (%s)', (locale) => {
    const t = (key: string, count?: number) =>
        messages[locale][`permissions.roles.${key}` as MessageKey].replace(':count', String(count));

    function renderIndex(roles: PermissionsRoleRow[]) {
        vi.mocked(usePage).mockReturnValue({
            url: '/permissions/roles',
            props: { locale },
        } as unknown as ReturnType<typeof usePage>);
        render(<Index roles={roles} query={{ sort: 'name', direction: 'asc' }} create="/permissions/roles/create" />, {
            wrapper: Ui,
        });
    }

    it('lists the roles in the application’s table, each opening its form', () => {
        renderIndex([
            { id: 1, name: 'Administrator', is_system: true, permissions: 12, href: '/permissions/roles/1/edit' },
            { id: 2, name: 'Vertrieb', is_system: false, permissions: 1, href: '/permissions/roles/2/edit' },
        ]);

        const table = screen.getByRole('table', { name: t('title') });
        expect(within(table).getByRole('columnheader', { name: t('permissions') })).toBeTruthy();
        expect(within(table).getByRole('link', { name: 'Vertrieb' }).getAttribute('href')).toBe(
            '/permissions/roles/2/edit',
        );
        expect(within(table).getByText(t('system'))).toBeTruthy();
        expect(within(table).getByText(t('count_other', 12))).toBeTruthy();
        expect(within(table).getByText(t('count_one', 1))).toBeTruthy();
    });

    // WCAG 1.4.11: a focus ring needs 3:1 against the page, which --ring has only when it is drawn solid.
    it('rings a focused role in the solid colour of the focus ring', () => {
        renderIndex([{ id: 2, name: 'Vertrieb', is_system: false, permissions: 1, href: '/permissions/roles/2/edit' }]);

        const classes = screen.getByRole('link', { name: 'Vertrieb' }).className.split(' ');
        expect(classes).toEqual(
            expect.arrayContaining(['focus-visible:after:ring-ring', 'focus-visible:after:ring-inset']),
        );
        expect(classes.filter((name) => /ring-ring\/\d+$/.test(name))).toEqual([]);
    });

    it('explains what a role is while there is none', () => {
        renderIndex([]);

        expect(screen.getByText(t('empty'))).toBeTruthy();
        expect(screen.getByRole('link', { name: t('new') }).getAttribute('href')).toBe('/permissions/roles/create');
    });
});
