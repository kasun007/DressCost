/** What a backup holds. */
export type BackupCounts = {
    workspaces: number;
    projects: number;
    items: number;
    materials: number;
    users: number;
};

/** The backup file in the backup folder. */
export type Backup = {
    /** e.g. "DressCost Backup 24 Nov 2026 at 11.23.dresscost". */
    name: string;
    /** "YYYY-MM-DD HH:MM:SS", local time. */
    created_at: string;
    /** In bytes. */
    size: number;
    /** Null when the file can't be read as a backup. */
    counts: BackupCounts | null;
};

export type Backups = {
    folder: string;
    /** Only the latest backup is kept; null before the first one. */
    latest: Backup | null;
};
