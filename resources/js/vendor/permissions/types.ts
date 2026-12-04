export interface Permission {
    name: string;
    label: string;
}

export interface PermissionGroup {
    label: string;
    permissions: Permission[];
}
