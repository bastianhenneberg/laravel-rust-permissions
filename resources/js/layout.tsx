import { Head } from '@inertiajs/react';
import { type ComponentProps, type ReactNode, useId } from 'react';

// A deliberate copy: the application's page header, form section and buttons, class for class. The
// package may not import from the application it runs in, yet its pages should look like the rest
// of it, so a change to those application parts belongs here too...

export function PageHeader({ title, actions }: { title: string; actions?: ReactNode }) {
    return (
        <header className="flex flex-wrap items-end justify-between gap-4">
            <Head title={title} />
            <h1 className="text-xl font-semibold">{title}</h1>
            {actions && <div className="flex items-center gap-2">{actions}</div>}
        </header>
    );
}

export function Section({
    title,
    description,
    children,
}: {
    title: string;
    description?: string;
    children: ReactNode;
}) {
    const id = useId();

    return (
        <section
            aria-labelledby={id}
            className="grid gap-x-10 gap-y-4 border-t pt-8 md:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]"
        >
            <div className="grid content-start gap-1">
                <h2 id={id} className="text-base font-medium">
                    {title}
                </h2>
                {description && <p className="text-sm leading-normal text-muted-foreground">{description}</p>}
            </div>
            <div className="flex w-full flex-col gap-7">{children}</div>
        </section>
    );
}

export function Footer({ children }: { children: ReactNode }) {
    return <div className="flex flex-wrap items-center justify-end gap-3 border-t pt-6">{children}</div>;
}

const button =
    'inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-md px-4 text-sm font-medium whitespace-nowrap transition-all outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50';

export const buttons = {
    primary: `${button} bg-primary text-primary-foreground hover:bg-primary/90`,
    outline: `${button} border bg-background shadow-xs hover:bg-accent hover:text-accent-foreground dark:border-input dark:bg-input/30 dark:hover:bg-input/50`,
    danger: `${button} text-destructive hover:bg-destructive/10`,
};

// The application's secondary badge...
export function Badge({ children }: { children: ReactNode }) {
    return (
        <span className="inline-flex w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-full border border-transparent bg-secondary px-2 py-0.5 text-xs font-medium whitespace-nowrap text-secondary-foreground">
            {children}
        </span>
    );
}

// The application's checkbox, drawn over a native input so the surrounding form still submits it...
export function Checkbox(props: Omit<ComponentProps<'input'>, 'type' | 'className'>) {
    return (
        <span className="relative grid size-4 shrink-0 place-items-center has-disabled:opacity-50">
            <input
                type="checkbox"
                {...props}
                className="peer size-4 appearance-none rounded-[4px] border border-input shadow-xs transition-shadow outline-none checked:border-primary checked:bg-primary focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:cursor-not-allowed dark:bg-input/30 dark:checked:bg-primary"
            />
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth={2}
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
                className="pointer-events-none absolute size-3.5 text-primary-foreground opacity-0 peer-checked:opacity-100"
            >
                <path d="M20 6 9 17l-5-5" />
            </svg>
        </span>
    );
}
