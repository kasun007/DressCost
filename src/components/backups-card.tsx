import { open as pickFile } from '@tauri-apps/plugin-dialog';
import {
    ArchiveRestore,
    DatabaseBackup,
    FileArchive,
    FolderOpen,
    FolderSearch,
    Radio,
    Send,
} from 'lucide-react';
import { useRef, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import {
    Card,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogTitle,
} from '@/components/ui/dialog';
import { api } from '@/lib/api';
import { refreshAuth } from '@/lib/auth';
import { LOCALE } from '@/lib/locale';
import { router } from '@/lib/router';
import type { Backup, BackupCounts, Backups } from '@/types';

const dateTime = new Intl.DateTimeFormat(LOCALE, {
    dateStyle: 'medium',
    timeStyle: 'short',
});

/** "2026-11-24 15:30:05" -> "24 Nov 2026, 3:30 pm". */
const when = (createdAt: string) =>
    dateTime.format(new Date(createdAt.replace(' ', 'T')));

function size(bytes: number): string {
    if (bytes < 1024 * 1024) {
        return `${Math.max(1, Math.round(bytes / 1024))} KB`;
    }

    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

const plural = (count: number, word: string) =>
    `${count} ${word}${count === 1 ? '' : 's'}`;

function contents(counts: BackupCounts): string {
    return [
        plural(counts.workspaces, 'workspace'),
        plural(counts.items, 'item'),
        plural(counts.materials, 'material'),
        plural(counts.users, 'user'),
    ].join(' · ');
}

const message = (error: unknown) =>
    error instanceof Error ? error.message : String(error);

/** A restore waiting for confirmation. */
type PendingRestore = {
    label: string;
    counts: BackupCounts;
    run: () => Promise<void>;
};

/**
 * The backup of everything (super admin only). Only the latest backup is
 * kept; it can be sent with AirDrop or the Share menu, shown in Finder or
 * restored. Any backup file can also be restored, e.g. one sent from
 * another Mac.
 */
export default function BackupsCard({ backups }: { backups: Backups }) {
    const [pending, setPending] = useState<PendingRestore | null>(null);
    const [busy, setBusy] = useState(false);
    const { latest } = backups;

    const backUp = async () => {
        setBusy(true);

        try {
            await api.backups.create();
            toast.success('Backup saved.', {
                description: 'It replaces the previous backup.',
            });
            router.reload();
        } catch (error) {
            toast.error(message(error));
        } finally {
            setBusy(false);
        }
    };

    const restoreFromFile = async () => {
        const path = await pickFile({
            title: 'Choose a DressCost backup',
            multiple: false,
            directory: false,
            filters: [{ name: 'DressCost backup', extensions: ['dresscost'] }],
        });

        if (!path) {
            return;
        }

        try {
            const counts = await api.backups.inspect(path);
            setPending({
                label: path.split('/').pop() ?? path,
                counts,
                run: () => api.backups.restoreFile(path),
            });
        } catch (error) {
            toast.error(message(error));
        }
    };

    const changeFolder = async () => {
        const path = await pickFile({
            title: 'Choose a folder for the backup',
            directory: true,
            defaultPath: backups.folder,
        });

        if (!path) {
            return;
        }

        try {
            await api.backups.setFolder(path);
            toast.success('The backup will be saved here.', {
                description: path,
            });
            router.reload();
        } catch (error) {
            toast.error(message(error));
        }
    };

    const confirmRestore = async () => {
        if (!pending) {
            return;
        }

        setBusy(true);

        try {
            await pending.run();
            setPending(null);
            toast.success('Backup restored.', {
                description: 'Please sign in again.',
            });
            // Everyone is signed out, as the accounts came from the backup.
            history.replaceState(null, '', '#/dashboard');
            refreshAuth();
        } catch (error) {
            toast.error(message(error));
        } finally {
            setBusy(false);
        }
    };

    return (
        <Card>
            <CardHeader>
                <CardTitle>Backup</CardTitle>
                <CardDescription>
                    A copy of everything: workspaces, items, materials, settings
                    and user accounts. DressCost backs up by itself once a day,
                    and before restoring, loading demo data or deleting all
                    data. Only the latest backup is kept.
                </CardDescription>
            </CardHeader>
            <CardContent className="space-y-5">
                {latest ? (
                    <LatestBackup
                        backup={latest}
                        onRestore={() =>
                            latest.counts &&
                            setPending({
                                label: `the backup from ${when(latest.created_at)}`,
                                counts: latest.counts,
                                run: () => api.backups.restore(latest.name),
                            })
                        }
                    />
                ) : (
                    <p className="rounded-xl border border-dashed p-6 text-center text-sm text-muted-foreground">
                        No backup yet. Back up now, or keep using DressCost and
                        it will back up by itself tomorrow.
                    </p>
                )}

                <div className="flex flex-wrap gap-3">
                    <Button onClick={backUp} disabled={busy}>
                        <DatabaseBackup /> Back up now
                    </Button>
                    <Button
                        variant="outline"
                        onClick={restoreFromFile}
                        disabled={busy}
                    >
                        <ArchiveRestore /> Restore from a file…
                    </Button>
                </div>

                <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-xl bg-muted/60 p-3 text-sm">
                    <div className="min-w-0 flex-1">
                        <p className="text-xs text-muted-foreground">
                            Saved in
                        </p>
                        <p
                            className="truncate font-medium"
                            title={backups.folder}
                        >
                            {backups.folder}
                        </p>
                    </div>
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() =>
                            api.backups
                                .openFolder()
                                .catch((error) => toast.error(message(error)))
                        }
                    >
                        <FolderOpen /> Open
                    </Button>
                    <Button variant="ghost" size="sm" onClick={changeFolder}>
                        <FolderSearch /> Change…
                    </Button>
                </div>
            </CardContent>

            <Dialog
                open={pending !== null}
                onOpenChange={(open) => !open && !busy && setPending(null)}
            >
                <DialogContent>
                    <DialogTitle>Restore this backup?</DialogTitle>
                    {pending && (
                        <DialogDescription asChild>
                            <div className="space-y-3">
                                <p>
                                    Everything in DressCost will be replaced
                                    with {pending.label}:
                                </p>
                                <p className="rounded-lg bg-muted p-3 font-medium text-foreground">
                                    {contents(pending.counts)}
                                </p>
                                <p>
                                    Your current data is backed up first, and
                                    that becomes the latest backup, so you can
                                    go back to it. Everyone is signed out, and
                                    usernames and passwords become the ones in
                                    the backup.
                                </p>
                            </div>
                        </DialogDescription>
                    )}
                    <DialogFooter className="gap-2">
                        <DialogClose asChild>
                            <Button variant="secondary" disabled={busy}>
                                Cancel
                            </Button>
                        </DialogClose>
                        <Button disabled={busy} onClick={confirmRestore}>
                            Restore
                        </Button>
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </Card>
    );
}

/** The latest backup: its name, what it holds, and how to send it. */
function LatestBackup({
    backup,
    onRestore,
}: {
    backup: Backup;
    onRestore: () => void;
}) {
    const sendButton = useRef<HTMLButtonElement>(null);

    const share = (delivery: 'airdrop' | 'send' | 'save') => {
        const rect = sendButton.current?.getBoundingClientRect();
        api.backups
            .share(
                backup.name,
                delivery,
                rect && {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                },
            )
            .catch((error) => toast.error(message(error)));
    };

    return (
        <div className="space-y-4 rounded-xl border p-4">
            <div className="flex items-start gap-3">
                <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-brand/10 text-brand-text">
                    <FileArchive className="size-5" />
                </div>
                <div className="min-w-0 flex-1">
                    <p className="truncate font-medium" title={backup.name}>
                        {backup.name}
                    </p>
                    <p className="text-sm text-muted-foreground">
                        {when(backup.created_at)} · {size(backup.size)}
                    </p>
                    <p className="text-sm text-muted-foreground">
                        {backup.counts
                            ? contents(backup.counts)
                            : "This file can't be read as a backup."}
                    </p>
                </div>
            </div>
            <div className="flex flex-wrap gap-2">
                <Button size="sm" onClick={() => share('airdrop')}>
                    <Radio /> AirDrop
                </Button>
                <Button
                    ref={sendButton}
                    size="sm"
                    variant="outline"
                    onClick={() => share('send')}
                >
                    <Send /> Send…
                </Button>
                <Button
                    size="sm"
                    variant="outline"
                    onClick={() => share('save')}
                >
                    <FolderOpen /> Show in Finder
                </Button>
                <Button
                    size="sm"
                    variant="outline"
                    disabled={!backup.counts}
                    onClick={onRestore}
                >
                    <ArchiveRestore /> Restore…
                </Button>
            </div>
        </div>
    );
}
