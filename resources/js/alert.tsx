import { type ReactNode } from 'react';

// shadcn's alert with its tokens, class for class, as the package may not import the application's
// components; it carries the lock its only notice needs...
export function LockedAlert({ children }: { children: ReactNode }) {
    return (
        <div
            role="note"
            className="relative grid w-full grid-cols-[calc(var(--spacing)*4)_1fr] items-start gap-x-3 gap-y-0.5 rounded-lg border bg-card px-4 py-3 text-sm text-card-foreground"
        >
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth={2}
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
                className="size-4 translate-y-0.5 text-current"
            >
                <rect width="18" height="11" x="3" y="11" rx="2" ry="2" />
                <path d="M7 11V7a5 5 0 0 1 10 0v4" />
            </svg>
            <div className="col-start-2 grid justify-items-start gap-1 text-sm text-muted-foreground [&_p]:leading-relaxed">
                {children}
            </div>
        </div>
    );
}
