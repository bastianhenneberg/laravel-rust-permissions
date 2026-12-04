import { usePage } from '@inertiajs/react';
import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vite-plus/test';

import { type MessageKey, messages } from '../../vendor/permissions/i18n';
import Form from '../../pages/vendor/permissions/roles/Form';
import { Ui } from '../ui';

const groups = [{ label: 'Users', permissions: [{ name: 'users.view', label: 'View users' }] }];

describe.each(['de', 'en'])('roles/Form (%s)', (locale) => {
    const t = (key: string) => messages[locale][`permissions.roles.${key}` as MessageKey];

    function renderForm(role: { id: number; name: string; is_system: boolean } | null) {
        vi.mocked(usePage).mockReturnValue({
            url: '/permissions/roles/1/edit',
            props: { locale, errors: {} },
        } as unknown as ReturnType<typeof usePage>);
        render(
            <Form
                role={role}
                granted={['users.view']}
                groups={groups}
                action="/permissions/roles/1"
                back="/permissions/roles"
            />,
            { wrapper: Ui },
        );
    }

    it('locks a system role behind a notice', () => {
        renderForm({ id: 1, name: 'Admin', is_system: true });

        expect(screen.getByRole('note').textContent).toBe(t('system_hint'));
        expect(screen.getByText(t('system'))).toBeTruthy();
        expect((screen.getByLabelText(t('name')) as HTMLInputElement).disabled).toBe(true);
        expect((screen.getByRole('checkbox', { name: 'View users' }) as HTMLInputElement).disabled).toBe(true);
        expect(screen.getByRole('link', { name: t('back') })).toBeTruthy();
        expect(screen.queryByRole('button', { name: t('save') })).toBeNull();
        expect(screen.queryByRole('button', { name: t('delete') })).toBeNull();
    });

    it('leaves an ordinary role editable', () => {
        renderForm({ id: 2, name: 'Editor', is_system: false });

        expect(screen.queryByRole('note')).toBeNull();
        expect((screen.getByLabelText(t('name')) as HTMLInputElement).disabled).toBe(false);
        expect((screen.getByRole('checkbox', { name: 'View users' }) as HTMLInputElement).checked).toBe(true);
        expect(screen.getByRole('button', { name: t('save') })).toBeTruthy();
        expect(screen.getByRole('button', { name: t('delete') })).toBeTruthy();
    });
});
