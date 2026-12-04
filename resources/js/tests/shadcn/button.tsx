import { type ComponentProps } from 'react';

export function Button({
    variant: _variant,
    asChild,
    children,
    ...props
}: ComponentProps<'button'> & { variant?: 'default' | 'outline' | 'destructive'; asChild?: boolean }) {
    return asChild ? children : <button {...props}>{children}</button>;
}
