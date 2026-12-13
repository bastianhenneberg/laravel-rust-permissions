import { usePage } from '@inertiajs/react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import { UserAccess } from '../../vendor/permissions/components/UserAccess';
import { type MessageKey, messages } from '../../vendor/permissions/i18n';

const access = {
    roles: [{ id: 7, name: 'Sales', permissions: ['users.view'] }],
    assigned: [],
    direct: [],
    switched_off: [],
    groups: [{ label: 'Users', permissions: [{ name: 'users.view', label: 'View users' }] }],
};

describe.each(['de', 'en'])('UserAccess (%s)', (locale) => {
    const t = (key: string) => messages[locale][`permissions.users.${key}` as MessageKey];

    it('locks a permission that a chosen role already grants, and frees it again', async () => {
        vi.mocked(usePage).mockReturnValue({ props: { locale, errors: {} } } as unknown as ReturnType<typeof usePage>);
        render(<UserAccess access={access} errors={{}} />);
        const permission = () => screen.getByRole('checkbox', { name: /View users/ }) as HTMLInputElement;

        expect(permission().disabled).toBe(false);
        expect(permission().name).toBe('permissions[]');
        expect(screen.queryByText(t('through_role'))).toBeNull();

        await userEvent.click(screen.getByRole('checkbox', { name: 'Sales' }));

        expect(permission().disabled).toBe(true);
        expect(permission().checked).toBe(true);
        expect(permission().name).toBe('');
        expect(screen.getByText(t('through_role'))).toBeTruthy();

        await userEvent.click(screen.getByRole('checkbox', { name: 'Sales' }));

        expect(permission().disabled).toBe(false);
        expect(permission().checked).toBe(false);
    });

    it('shows the permissions of switched-off modules given directly, ticked and locked', () => {
        vi.mocked(usePage).mockReturnValue({ props: { locale, errors: {} } } as unknown as ReturnType<typeof usePage>);
        render(
            <UserAccess
                access={{ ...access, switched_off: [{ name: 'invoices.send', label: 'Send invoices' }] }}
                errors={{}}
            />,
        );

        const stored = screen.getByRole('checkbox', { name: 'Send invoices' }) as HTMLInputElement;
        expect(stored.checked).toBe(true);
        expect(stored.disabled).toBe(true);
        expect(stored.name).toBe('');
        expect(screen.getByText(messages[locale]['permissions.switched_off.title'])).toBeTruthy();
    });
});
