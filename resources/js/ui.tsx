import { type ComponentProps, type ComponentType, createContext, type ReactNode, useContext } from 'react';

/**
 * The application's own components, which the package's pages and `UserAccess` are built from, so
 * they look and behave like the rest of the application. The shapes are shadcn/ui's: an application
 * that uses it hands its components in as they are.
 */
export interface PermissionsComponents {
    PageHeader: ComponentType<{ title: string; description?: string; actions?: ReactNode }>;
    FormSection: ComponentType<{ title: string; description?: string; children: ReactNode }>;
    FormFooter: ComponentType<{ children: ReactNode }>;
    Button: ComponentType<
        ComponentProps<'button'> & { variant?: 'default' | 'outline' | 'destructive'; asChild?: boolean }
    >;
    Badge: ComponentType<{ variant?: 'secondary'; children: ReactNode }>;
    Alert: ComponentType<ComponentProps<'div'>>;
    AlertDescription: ComponentType<{ children: ReactNode }>;
    Field: ComponentType<{ 'data-invalid'?: boolean; orientation?: 'horizontal'; children: ReactNode }>;
    FieldLabel: ComponentType<ComponentProps<'label'>>;
    FieldError: ComponentType<{ children?: ReactNode }>;
    Input: ComponentType<ComponentProps<'input'>>;
    Checkbox: ComponentType<{
        id?: string;
        name?: string;
        value?: string;
        checked?: boolean;
        defaultChecked?: boolean;
        disabled?: boolean;
        onCheckedChange?: (checked: boolean | 'indeterminate') => void;
    }>;
    Table: ComponentType<ComponentProps<'table'>>;
    TableHeader: ComponentType<ComponentProps<'thead'>>;
    TableBody: ComponentType<ComponentProps<'tbody'>>;
    TableRow: ComponentType<ComponentProps<'tr'>>;
    TableHead: ComponentType<ComponentProps<'th'>>;
    TableCell: ComponentType<ComponentProps<'td'>>;
}

const Components = createContext<PermissionsComponents | null>(null);

/** Hands the application's components to every page and component of the package below it. */
export function PermissionsUi({ components, children }: { components: PermissionsComponents; children: ReactNode }) {
    return <Components.Provider value={components}>{children}</Components.Provider>;
}

export function useComponents(): PermissionsComponents {
    const components = useContext(Components);

    if (!components) {
        throw new Error('laravel-rust-permissions: render its pages inside <PermissionsUi components={…}>.');
    }

    return components;
}
