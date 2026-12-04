import { type ReactNode } from 'react';

import { type PermissionsComponents, type PermissionsTableProps, PermissionsUi } from '../../vendor/permissions/ui';

// Plain elements in place of the application's components: the tests check the pages, not how an
// application draws them...
const components: PermissionsComponents = {
    PageHeader: ({ title, actions }) => (
        <header>
            <h1>{title}</h1>
            {actions}
        </header>
    ),
    FormSection: ({ title, children }) => (
        <section>
            <h2>{title}</h2>
            {children}
        </section>
    ),
    FormFooter: ({ children }) => <div>{children}</div>,
    Button: ({ variant: _variant, asChild, children, ...props }) =>
        asChild ? children : <button {...props}>{children}</button>,
    Badge: ({ children }) => <span>{children}</span>,
    Alert: (props) => <div {...props} />,
    AlertDescription: ({ children }) => <div>{children}</div>,
    Field: ({ children }) => <div>{children}</div>,
    FieldLabel: (props) => <label {...props} />,
    FieldError: ({ children }) => (children ? <p role="alert">{children}</p> : null),
    Input: (props) => <input {...props} />,
    Checkbox: ({ onCheckedChange, ...props }) => (
        <input type="checkbox" onChange={(event) => onCheckedChange?.(event.target.checked)} {...props} />
    ),
    DataTable: <T extends object>({ label, columns, rows, rowKey, empty }: PermissionsTableProps<T>) => (
        <table aria-label={label}>
            <thead>
                <tr>
                    {columns.map((column) => (
                        <th key={column.id}>{column.header}</th>
                    ))}
                </tr>
            </thead>
            <tbody>
                {rows.length === 0 ? (
                    <tr>
                        <td>{empty}</td>
                    </tr>
                ) : (
                    rows.map((row) => (
                        <tr key={rowKey(row)}>
                            {columns.map((column) => (
                                <td key={column.id}>{column.cell(row)}</td>
                            ))}
                        </tr>
                    ))
                )}
            </tbody>
        </table>
    ),
};

export function Ui({ children }: { children: ReactNode }) {
    return <PermissionsUi components={components}>{children}</PermissionsUi>;
}
