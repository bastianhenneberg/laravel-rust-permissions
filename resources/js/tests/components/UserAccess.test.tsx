import { usePage } from '@inertiajs/react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import { UserAccess } from '../../vendor/permissions/components/UserAccess';
import { messages } from '../../vendor/permissions/i18n';

const access = {
    roles: [
        { id: 7, name: 'Sales', permissions: ['users.view'] },
        { id: 8, name: 'Support', permissions: ['users.view'] },
    ],
    assigned: [],
    direct: [],
    switched_off: [],
    groups: [
        {
            label: 'Users',
            permissions: [
                { name: 'users.view', label: 'View users' },
                { name: 'users.manage', label: 'Manage users' },
            ],
        },
    ],
};

describe.each(['de', 'en'])('UserAccess (%s)', (locale) => {
    const throughRoles = (roles: string) => messages[locale]['permissions.users.through_role'].replace(':roles', roles);
    const permission = () => screen.getByRole('checkbox', { name: 'View users' }) as HTMLInputElement;

    function show(direct: string[], assigned: number[]) {
        vi.mocked(usePage).mockReturnValue({ props: { locale, errors: {} } } as unknown as ReturnType<typeof usePage>);
        const { container } = render(
            <form>
                <UserAccess access={{ ...access, direct, assigned }} errors={{}} />
            </form>,
        );

        return () => new FormData(container.querySelector('form') ?? undefined).getAll('permissions[]');
    }

    it('sends a permission given directly that a role grants too, and still after the role goes', async () => {
        const sent = show(['users.view'], [7]);

        expect(sent()).toEqual(['users.view']);

        await userEvent.click(screen.getByRole('checkbox', { name: 'Sales' }));

        expect(sent()).toEqual(['users.view']);
    });

    it('leaves a permission only a role grants unticked, and sends it once ticked', async () => {
        const sent = show([], [7]);

        expect(permission().checked).toBe(false);
        expect(sent()).toEqual([]);

        await userEvent.click(permission());

        expect(sent()).toEqual(['users.view']);
    });

    it('keeps what was ticked while the roles change', async () => {
        const sent = show(['users.view'], []);

        await userEvent.click(permission());
        await userEvent.click(screen.getByRole('checkbox', { name: 'Sales' }));
        await userEvent.click(screen.getByRole('checkbox', { name: 'Sales' }));

        expect(sent()).toEqual([]);
    });

    it('names the chosen roles that grant a permission, as the description of its box', async () => {
        show([], [7]);
        const described = () =>
            document.getElementById(permission().getAttribute('aria-describedby') ?? '')?.textContent;

        expect(described()).toBe(throughRoles('Sales'));

        await userEvent.click(screen.getByRole('checkbox', { name: 'Support' }));
        expect(described()).toBe(throughRoles('Sales, Support'));

        await userEvent.click(screen.getByRole('checkbox', { name: 'Sales' }));
        await userEvent.click(screen.getByRole('checkbox', { name: 'Support' }));
        expect(permission().hasAttribute('aria-describedby')).toBe(false);
        expect(screen.queryByText(throughRoles('Support'))).toBeNull();
        expect(screen.getByRole('checkbox', { name: 'Manage users' }).hasAttribute('aria-describedby')).toBe(false);
    });

    // A long name without spaces pushed the form past the edge of a phone.
    it('breaks a long name of a role, and of a permission switched off', () => {
        vi.mocked(usePage).mockReturnValue({ props: { locale, errors: {} } } as unknown as ReturnType<typeof usePage>);
        render(
            <UserAccess
                access={{ ...access, switched_off: [{ name: 'invoices.send', label: 'Send invoices' }] }}
                errors={{}}
            />,
        );

        for (const name of ['Sales', 'Send invoices']) {
            expect(screen.getByRole('checkbox', { name }).closest('label')?.className).toContain('wrap-anywhere');
        }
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
