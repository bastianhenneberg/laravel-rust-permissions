import { type ComponentProps } from 'react';

export function Badge({ variant: _variant, ...props }: ComponentProps<'span'> & { variant?: 'default' | 'secondary' }) {
    return <span {...props} />;
}
