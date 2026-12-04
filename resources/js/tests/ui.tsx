import { type ReactNode } from 'react';

import { type PermissionsTableProps, PermissionsUi } from '../vendor/permissions/ui';

// A plain table in place of the application's: the tests check the pages, not how an application
// draws its lists...
function DataTable<T extends object>({ label, columns, rows, rowKey, empty }: PermissionsTableProps<T>) {
    return (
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
    );
}

export function Ui({ children }: { children: ReactNode }) {
    return <PermissionsUi DataTable={DataTable}>{children}</PermissionsUi>;
}
