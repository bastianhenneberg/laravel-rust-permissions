import { usePage } from '@inertiajs/react';
import { renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vite-plus/test';

import { messages, useTranslation } from '../vendor/permissions/i18n';

function translation(props: Record<string, unknown>) {
    vi.mocked(usePage).mockReturnValue({ props } as unknown as ReturnType<typeof usePage>);

    return renderHook(() => useTranslation()).result.current;
}

describe('useTranslation', () => {
    it('replaces each placeholder by its whole name', () => {
        const { t } = translation({
            locale: 'en',
            translations: { permissions: { roles: { count_other: ':counter of :count' } } },
        });

        expect(t('permissions.roles.count_other', { count: 3, counter: 7 })).toBe('7 of 3');
    });

    it.each([
        ['en', 1, '1 permission'],
        ['en', 2, '2 permissions'],
        ['de', 1, '1 Recht'],
        ['de', 0, '0 Rechte'],
        ['de-AT', 1, '1 Recht'],
        ['de_DE', 2, '2 Rechte'],
        ['pt_BR', 2, '2 permissions'],
        ['', 1, '1 permission'],
    ])('counts in %s by the language’s plural rules: %i', (locale, count, text) => {
        expect(translation({ locale }).count('permissions.roles.count', count)).toBe(text);
    });

    it.each(['constructor', '__proto__', 'toString'])(
        'takes English for a locale named like a property every object has: %s',
        (locale) => {
            const { t } = translation({ locale });

            expect(t('permissions.roles.title')).toBe('Roles');
        },
    );

    it('leaves a placeholder named like a property every object has as it is', () => {
        const { t } = translation({
            locale: 'en',
            translations: { permissions: { roles: { title: 'Roles of :constructor' } } },
        });

        expect(t('permissions.roles.title')).toBe('Roles of :constructor');
    });

    it('takes the other form for a plural form the package has no wording for', () => {
        // Polish says "few" for 3, which the package's English, the fallback, doesn't have.
        expect(translation({ locale: 'pl' }).count('permissions.roles.count', 3)).toBe('3 permissions');
    });

    it.each([
        ['by its whole key', { 'permissions.roles.title': 'Our wording', 'Manage users': 'Manage the users' }],
        ['by groups', { permissions: { roles: { title: 'Our wording' } }, 'Manage users': 'Manage the users' }],
    ])('prefers the texts of the application, shared %s', (_, translations) => {
        const { t, label } = translation({ locale: 'en', translations });

        expect(t('permissions.roles.title')).toBe('Our wording');
        expect(label('Manage users')).toBe('Manage the users');
        // What the application has no text for stays the package's, and a label without a translation its English.
        expect(t('permissions.roles.new')).toBe(messages.en['permissions.roles.new']);
        expect(label('Keep notes')).toBe('Keep notes');
    });
});

// The package writes American English: a British spelling among its texts is a slip.
const BRITISH =
    /\b\w*(recognis|organis|authoris|normalis|colour|behaviour|favour|neighbour|licence|cancell(ed|ing)|centre|labelled(?!by)|misspelt)\w*/i;

describe('the English texts', () => {
    it('use American spelling', () => {
        const british = Object.entries(messages.en).filter(([, text]) => BRITISH.test(text));

        expect(british).toEqual([]);
    });
});
