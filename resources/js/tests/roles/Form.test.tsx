import { router, usePage } from '@inertiajs/react';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vite-plus/test';

import { type Role } from '@/wayfinder/pages';

import { type MessageKey, messages } from '../../vendor/permissions/i18n';
import Form from '../../pages/vendor/permissions/roles/Form';
import { Ui } from '../ui';

const groups = [{ label: 'Users', permissions: [{ name: 'users.view', label: 'View users' }] }];

describe.each(['de', 'en'])('roles/Form (%s)', (locale) => {
    const t = (key: string) => messages[locale][`permissions.roles.${key}` as MessageKey];

    function renderForm(
        role: Pick<Role, 'id' | 'name' | 'is_system'> | null,
        held = false,
        errors: Record<string, string> = {},
        switchedOff: { name: string; label: string }[] = [],
        notHeld: string[] = [],
    ) {
        vi.mocked(usePage).mockReturnValue({
            url: '/permissions/roles/1/edit',
            props: { locale, errors },
        } as unknown as ReturnType<typeof usePage>);
        render(
            <Form
                role={role && { ...role, created_at: '2026-12-10T08:00:00Z', updated_at: '2026-12-10T08:00:00Z' }}
                held={held}
                granted={['users.view']}
                not_held={notHeld}
                switched_off={switchedOff}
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

    // A long name without spaces pushed the page past the edge of a phone.
    it('breaks a long name of the role in the title', () => {
        renderForm({ id: 4, name: 'Billing', is_system: false });

        expect(screen.getByRole('heading', { level: 1, name: /Billing/ }).className).toContain('wrap-anywhere');
    });

    it('shows what the role stores of switched-off modules, ticked and locked, and never sends it', () => {
        const switchedOff = (key: string) => messages[locale][`permissions.switched_off.${key}` as MessageKey];
        renderForm({ id: 4, name: 'Billing', is_system: false }, false, {}, [
            { name: 'invoices.send', label: 'Send invoices' },
        ]);

        const stored = screen.getByRole('checkbox', { name: 'Send invoices' }) as HTMLInputElement;
        expect(stored.checked).toBe(true);
        expect(stored.disabled).toBe(true);
        expect(stored.name).toBe('');
        expect(screen.getByText(switchedOff('title'))).toBeTruthy();
        expect(screen.getByText(switchedOff('hint'))).toBeTruthy();
    });

    it('shows a refused deletion at the switched-off permissions the person deleting doesn’t hold, naming them', () => {
        const refusal = 'You can only take away what you hold yourself.';
        renderForm(
            { id: 4, name: 'Billing', is_system: false },
            false,
            { switched_off: refusal },
            [
                { name: 'invoices.send', label: 'Send invoices' },
                { name: 'invoices.view', label: 'View invoices' },
            ],
            ['invoices.send'],
        );

        const alert = screen.getByRole('alert');
        expect(alert.textContent).toBe(`${refusal} ${t('not_held').replace(':permissions', 'Send invoices')}`);
        const section = screen.getByText(messages[locale]['permissions.switched_off.title']);
        expect(section.compareDocumentPosition(alert) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it('shows a refused deletion at the permissions, naming those the person deleting doesn’t hold', () => {
        const refusal = 'You can only take away what you hold yourself.';
        renderForm(
            { id: 4, name: 'Billing', is_system: false },
            false,
            { permissions: refusal },
            [{ name: 'invoices.send', label: 'Send invoices' }],
            ['users.view', 'invoices.send'],
        );

        const alert = screen.getByRole('alert');
        expect(alert.textContent).toBe(`${refusal} ${t('not_held').replace(':permissions', 'View users')}`);
        const section = screen.getByText(messages[locale]['permissions.switched_off.title']);
        expect(section.compareDocumentPosition(alert) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();
    });

    it('has no switched-off section while nothing is stored of one', () => {
        renderForm({ id: 2, name: 'Editor', is_system: false });

        expect(screen.queryByText(messages[locale]['permissions.switched_off.title'])).toBeNull();
    });

    it('leaves an ordinary role editable', () => {
        renderForm({ id: 2, name: 'Editor', is_system: false });

        expect(screen.queryByRole('note')).toBeNull();
        expect((screen.getByLabelText(t('name')) as HTMLInputElement).disabled).toBe(false);
        expect((screen.getByRole('checkbox', { name: 'View users' }) as HTMLInputElement).checked).toBe(true);
        expect(screen.getByRole('button', { name: t('save') })).toBeTruthy();
        expect(screen.getByRole('button', { name: t('delete') })).toBeTruthy();
        expect(screen.queryByLabelText(t('current_password'))).toBeNull();
    });

    it('asks for the password of a role people hold and sends it when deleting', async () => {
        renderForm({ id: 3, name: 'Sales', is_system: false }, true, { current_password: 'Wrong password.' });

        expect(screen.getByText(t('confirm_hint'))).toBeTruthy();
        expect(screen.getByText('Wrong password.')).toBeTruthy();
        await userEvent.type(screen.getByLabelText(t('current_password')), 'secret');
        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        await userEvent.click(screen.getByRole('button', { name: t('confirm_delete') }));

        expect(vi.mocked(router).delete.mock.calls).toEqual([
            [
                '/permissions/roles/1',
                { data: { current_password: 'secret' }, onStart: expect.any(Function), onFinish: expect.any(Function) },
            ],
        ]);
    });

    it('keeps asking while the password is typed after the first click, and deletes with it', async () => {
        vi.mocked(router).delete.mockClear();
        renderForm({ id: 3, name: 'Sales', is_system: false }, true);

        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        await userEvent.type(screen.getByLabelText(t('current_password')), 'secret');
        await userEvent.click(screen.getByRole('button', { name: t('confirm_delete') }));

        expect(vi.mocked(router).delete.mock.calls).toEqual([
            [
                '/permissions/roles/1',
                { data: { current_password: 'secret' }, onStart: expect.any(Function), onFinish: expect.any(Function) },
            ],
        ]);
    });

    it('takes the question back when the focus leaves the typed password for anything but the button', async () => {
        renderForm({ id: 3, name: 'Sales', is_system: false }, true);

        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        await userEvent.type(screen.getByLabelText(t('current_password')), 'secret');
        await userEvent.click(screen.getByLabelText(t('name')));

        expect(screen.getByRole('button', { name: t('delete') })).toBeTruthy();
        expect(screen.queryByRole('button', { name: t('confirm_delete') })).toBeNull();
    });

    it('takes the question back when the keyboard leaves the password the other way', async () => {
        renderForm({ id: 3, name: 'Sales', is_system: false }, true);

        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        await userEvent.click(screen.getByLabelText(t('current_password')));
        await userEvent.tab({ shift: true });

        expect(screen.queryByRole('button', { name: t('confirm_delete') })).toBeNull();
    });

    it('deletes by keyboard alone: the question stands from the button to the password and back', async () => {
        vi.mocked(router).delete.mockClear();
        renderForm({ id: 3, name: 'Sales', is_system: false }, true);

        screen.getByRole('button', { name: t('delete') }).focus();
        await userEvent.keyboard('{Enter}');
        await userEvent.click(screen.getByLabelText(t('current_password')));
        await userEvent.keyboard('secret');
        screen.getByRole('button', { name: t('confirm_delete') }).focus();
        await userEvent.keyboard('{Enter}');

        expect(vi.mocked(router).delete.mock.calls).toHaveLength(1);
        expect(vi.mocked(router).delete.mock.calls[0][1]?.data).toEqual({ current_password: 'secret' });
    });

    it('takes the question back once the focus goes anywhere but the password', async () => {
        renderForm({ id: 3, name: 'Sales', is_system: false }, true);

        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        await userEvent.click(screen.getByLabelText(t('name')));

        expect(screen.getByRole('button', { name: t('delete') })).toBeTruthy();
        expect(screen.queryByRole('button', { name: t('confirm_delete') })).toBeNull();
    });

    it('locks the delete button while the deletion is on its way', async () => {
        vi.mocked(router).delete.mockClear();
        renderForm({ id: 4, name: 'Support', is_system: false });

        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        const confirm = screen.getByRole('button', { name: t('confirm_delete') }) as HTMLButtonElement;
        await userEvent.click(confirm);
        const [, options] = vi.mocked(router).delete.mock.calls[0];
        act(() => options?.onStart?.({} as never));

        expect(confirm.disabled).toBe(true);
        await userEvent.click(confirm);
        expect(vi.mocked(router).delete.mock.calls).toHaveLength(1);

        act(() => options?.onFinish?.({} as never));
        expect(confirm.disabled).toBe(false);
    });

    it('asks again after a refused deletion, rather than deleting on the next click', async () => {
        vi.mocked(router).delete.mockClear();
        renderForm({ id: 4, name: 'Support', is_system: false });

        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        await userEvent.click(screen.getByRole('button', { name: t('confirm_delete') }));
        const [, options] = vi.mocked(router).delete.mock.calls[0];
        act(() => {
            options?.onStart?.({} as never);
            options?.onError?.({ permissions: 'You can only take away what you hold yourself.' });
            options?.onFinish?.({} as never);
        });

        await userEvent.click(screen.getByRole('button', { name: t('delete') }));
        expect(screen.getByRole('button', { name: t('confirm_delete') })).toBeTruthy();
        expect(vi.mocked(router).delete.mock.calls).toHaveLength(1);
    });

    it('sends a changed list with the one it showed, empty once every box is unticked', async () => {
        vi.mocked(router).patch.mockClear();
        renderForm({ id: 5, name: 'Editor', is_system: false });

        await userEvent.click(screen.getByRole('checkbox', { name: 'View users' }));
        await userEvent.click(screen.getByRole('button', { name: t('save') }));

        const [url, data] = vi.mocked(router).patch.mock.calls[0];
        expect([url, data]).toEqual([
            '/permissions/roles/1',
            { name: 'Editor', name_seen: 'Editor', permissions: [], permissions_seen: ['users.view'] },
        ]);
    });

    it('leaves the permissions out when only the name changes', async () => {
        vi.mocked(router).patch.mockClear();
        renderForm({ id: 5, name: 'Editor', is_system: false });

        await userEvent.type(screen.getByLabelText(t('name')), 's');
        await userEvent.click(screen.getByRole('button', { name: t('save') }));

        expect(vi.mocked(router).patch.mock.calls[0][1]).toEqual({ name: 'Editors', name_seen: 'Editor' });
    });

    it('compares with what it showed when it opened, whatever the page brings after a refused save', async () => {
        vi.mocked(router).patch.mockClear();
        const page = (granted: string[]) => (
            <Form
                role={{ id: 5, name: 'Editor', is_system: false, created_at: '', updated_at: '' }}
                held={false}
                granted={granted}
                not_held={[]}
                switched_off={[]}
                groups={groups}
                action="/permissions/roles/5"
                back="/permissions/roles"
            />
        );
        vi.mocked(usePage).mockReturnValue({
            url: '/permissions/roles/5/edit',
            props: { locale, errors: {} },
        } as unknown as ReturnType<typeof usePage>);
        const { rerender } = render(page(['users.view']), { wrapper: Ui });

        rerender(page([]));
        await userEvent.click(screen.getByRole('button', { name: t('save') }));

        expect(vi.mocked(router).patch.mock.calls[0][1]).toEqual({ name: 'Editor', name_seen: 'Editor' });
    });

    it('sends a new role whole', async () => {
        vi.mocked(router).post.mockClear();
        renderForm(null);

        await userEvent.type(screen.getByLabelText(t('name')), 'Editor');
        await userEvent.click(screen.getByRole('button', { name: t('save') }));

        expect(vi.mocked(router).post.mock.calls[0][1]).toEqual({ name: 'Editor', permissions: ['users.view'] });
    });

    it('asks no password of a system role, held or not', () => {
        renderForm({ id: 1, name: 'Admin', is_system: true }, true);

        expect(screen.queryByLabelText(t('current_password'))).toBeNull();
    });
});
