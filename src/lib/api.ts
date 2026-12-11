import { invoke } from '@tauri-apps/api/core';
import type {
    BackupCounts,
    JoinableMac,
    ReportFilters,
    SyncParts,
    SyncStatus,
} from '@/types';

/** Validation messages keyed by field, e.g. `materials.0.quantity`. */
export type FieldErrors = Record<string, string>;

/** A failed command: field errors for forms, or a message to show. */
export class ApiError extends Error {
    constructor(
        message: string,
        public readonly errors: FieldErrors = {},
    ) {
        super(message);
    }

    get isValidation(): boolean {
        return Object.keys(this.errors).length > 0;
    }
}

type CommandError =
    | { kind: 'validation'; errors: FieldErrors }
    | { kind: 'message'; message: string };

/** Call a command in the Rust backend. Failures are thrown as `ApiError`. */
export async function call<T>(
    command: string,
    args?: Record<string, unknown>,
): Promise<T> {
    try {
        return await invoke<T>(command, args);
    } catch (error) {
        const failure = error as CommandError | string;

        if (typeof failure === 'object' && failure?.kind === 'validation') {
            throw new ApiError('Please check the form.', failure.errors);
        }

        throw new ApiError(
            typeof failure === 'object' && failure?.kind === 'message'
                ? failure.message
                : String(failure),
        );
    }
}

/** File types a project's costing or a report can be exported as. */
export type ExportFormat = 'pdf' | 'xlsx';

/**
 * What happens to an exported file: send it with the Share menu, show it in
 * Finder, or open it (e.g. in Preview, to print).
 */
export type Delivery = 'send' | 'save' | 'open';

/** The button the Share menu points from. */
export type Anchor = { x: number; y: number; width: number; height: number };

/** Form values as sent to the backend (numbers may still be strings). */
export type Input = Record<string, unknown>;

/** Every change the app can make. Saves return the record's id. */
export const api = {
    workspaces: {
        save: (id: number | null, input: Input) =>
            call<number>('save_workspace', { id, input }),
        delete: (id: number) => call<void>('delete_workspace', { id }),
    },
    projects: {
        save: (id: number | null, input: Input) =>
            call<number>('save_project', { id, input }),
        delete: (id: number) => call<void>('delete_project', { id }),
        /** Save the costing as a file, then deliver it; returns its path. */
        export: (
            id: number,
            format: ExportFormat,
            delivery: Delivery,
            anchor?: Anchor,
        ) => call<string>('export_project', { id, format, delivery, anchor }),
        /** Save the stock and sales (made, sold, left) as a file, then deliver it. */
        exportStock: (
            id: number,
            format: ExportFormat,
            delivery: Delivery,
            anchor?: Anchor,
        ) => call<string>('export_stock', { id, format, delivery, anchor }),
    },
    materials: {
        save: (id: number | null, input: Input) =>
            call<number>('save_material', { id, input }),
        delete: (id: number) => call<void>('delete_material', { id }),
    },
    items: {
        save: (projectId: number, itemId: number | null, input: Input) =>
            call<number>('save_item', { projectId, itemId, input }),
        delete: (projectId: number, itemId: number) =>
            call<void>('delete_item', { projectId, itemId }),
    },
    sales: {
        /** Record pieces of an item sold, or change a recorded sale. */
        save: (itemId: number, saleId: number | null, input: Input) =>
            call<number>('save_sale', { itemId, saleId, input }),
        delete: (itemId: number, saleId: number) =>
            call<void>('delete_sale', { itemId, saleId }),
    },
    reports: {
        /** Save the report with these filters as a file, then deliver it. */
        export: (
            filters: ReportFilters,
            format: ExportFormat,
            delivery: Delivery,
            anchor?: Anchor,
        ) =>
            call<string>('export_report', {
                filters,
                format,
                delivery,
                anchor,
            }),
    },
    users: {
        save: (id: number | null, input: Input) =>
            call<number>('save_user', { id, input }),
        delete: (id: number) => call<void>('delete_user', { id }),
    },
    account: {
        changePassword: (input: Input) =>
            call<void>('change_password', { input }),
    },
    settings: {
        save: (input: Input) => call<void>('save_settings', { input }),
        loadDemoData: () => call<void>('load_demo_data'),
        eraseAll: () => call<void>('erase_all_data'),
    },
    backups: {
        /** Back up everything now, replacing the previous backup. */
        create: () => call<string>('create_backup'),
        /** Restore the backup in the backup folder, by file name. */
        restore: (name: string) => call<void>('restore_backup', { name }),
        /** Restore any backup file, by path. */
        restoreFile: (path: string) => call<void>('restore_backup', { path }),
        /** What a backup file holds; fails if it isn't a backup. */
        inspect: (path: string) =>
            call<BackupCounts>('inspect_backup', { path }),
        share: (
            name: string,
            delivery: 'airdrop' | 'send' | 'save',
            anchor?: Anchor,
        ) => call<void>('share_backup', { name, delivery, anchor }),
        setFolder: (path: string) => call<void>('set_backup_folder', { path }),
        openFolder: () => call<void>('open_backup_folder'),
    },
    sync: {
        status: () => call<SyncStatus>('sync_status'),
        /** Show a code so another Mac can join; resolves to the code. */
        startPairing: () => call<string>('sync_start_pairing'),
        stopPairing: () => call<void>('sync_stop_pairing'),
        /** Macs on this Wi-Fi showing a code. */
        discover: () => call<JoinableMac[]>('sync_discover'),
        /** Join a Mac with its code, syncing `parts`. */
        join: (id: string, code: string, parts: SyncParts) =>
            call<{ name: string; signed_out: boolean }>('sync_join', {
                id,
                code,
                parts,
            }),
        setParts: (parts: SyncParts) => call<void>('sync_set_parts', { parts }),
        now: () => call<void>('sync_now'),
        leave: () => call<void>('sync_leave'),
    },
};

/** Report filters from a URL query, ignoring anything malformed. */
export function reportFiltersFrom(query: URLSearchParams): ReportFilters {
    const id = (key: string) => {
        const value = Number(query.get(key));

        return Number.isInteger(value) && value > 0 ? value : null;
    };

    return {
        workspace_id: id('workspace_id'),
        project_id: id('project_id'),
        cost_type: query.get('cost_type') || null,
        from: query.get('from') || null,
        to: query.get('to') || null,
    };
}
