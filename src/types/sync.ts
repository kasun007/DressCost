/** Another Mac of this Mac's sync group. */
export type SyncPeer = {
    id: string;
    /** e.g. "Kasun's MacBook Air". */
    name: string;
    /** On this Wi-Fi with DressCost open. */
    online: boolean;
    /** "YYYY-MM-DD HH:MM:SS"; null if it hasn't synced since DressCost opened. */
    last_synced_at: string | null;
    error: string | null;
};

/** What a Mac syncs. Costings are workspaces, projects, items and materials. */
export type SyncParts = {
    costings: boolean;
    users: boolean;
    settings: boolean;
};

export type SyncStatus = {
    /** Whether this Mac syncs with others. */
    enabled: boolean;
    /** What this Mac syncs; two Macs sync what both have chosen. */
    parts: SyncParts;
    /** This Mac's name. */
    device_name: string;
    peers: SyncPeer[];
    /** The code shown so another Mac can join, while it works. */
    pairing: { code: string; seconds_left: number } | null;
};

/** A Mac on this Wi-Fi showing a pairing code. */
export type JoinableMac = { id: string; name: string };
