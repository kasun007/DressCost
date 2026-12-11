/** What a user can be allowed to do (see PERMISSIONS in src-tauri/src/auth.rs). */
export type Permission =
    | 'workspaces'
    | 'items'
    | 'materials'
    | 'sales'
    | 'reports'
    | 'profit'
    | 'export';

export type User = {
    id: number;
    username: string;
    is_super_admin: boolean;
    active: boolean;
    /** Everything the user may do; the super admin has every permission. */
    permissions: Permission[];
    last_sign_in_at: string | null;
    created_at: string;
};

export type PermissionInfo = {
    key: Permission;
    label: string;
    description: string;
};
