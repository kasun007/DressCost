import { Database, RotateCcw, Trash2 } from 'lucide-react';
import { useState } from 'react';
import ActionForm, { runAction } from '@/components/action-form';
import AppearanceTabs from '@/components/appearance-tabs';
import BackupsCard from '@/components/backups-card';
import SyncCard from '@/components/sync-card';
import Heading from '@/components/heading';
import InputError from '@/components/input-error';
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
    DialogTrigger,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { api } from '@/lib/api';
import { Head } from '@/lib/router';
import { settings } from '@/routes';
import type { Backups, SyncStatus } from '@/types';

type Props = {
    currency: string;
    counts: {
        workspaces: number;
        projects: number;
        items: number;
        materials: number;
    };
    backups: Backups;
    sync: SyncStatus;
};

export default function Settings({ currency, counts, backups, sync }: Props) {
    const hasData = Object.values(counts).some((count) => count > 0);
    const synced = sync.enabled
        ? ' Your other synced Macs get the same change.'
        : '';

    return (
        <>
            <Head title="Settings" />

            <div className="max-w-3xl space-y-6 p-4 md:p-6">
                <Heading
                    title="Settings"
                    description="Everything is saved on this computer."
                />

                <Card>
                    <CardHeader>
                        <CardTitle>Currency</CardTitle>
                        <CardDescription>
                            All costs and prices are shown in this currency.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ActionForm
                            action={(values) => api.settings.save(values)}
                            success="Currency saved."
                            className="flex flex-wrap items-start gap-3"
                        >
                            {({ processing, errors }) => (
                                <>
                                    <div className="grid gap-2">
                                        <Label htmlFor="currency">
                                            Currency code
                                        </Label>
                                        <Input
                                            id="currency"
                                            name="currency"
                                            defaultValue={currency}
                                            maxLength={3}
                                            className="w-28 uppercase"
                                            placeholder="LKR"
                                            required
                                        />
                                        <InputError message={errors.currency} />
                                    </div>
                                    <Button
                                        type="submit"
                                        className="mt-[1.375rem]"
                                        disabled={processing}
                                    >
                                        Save
                                    </Button>
                                </>
                            )}
                        </ActionForm>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Appearance</CardTitle>
                        <CardDescription>
                            Light, dark, or follow your computer.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <AppearanceTabs />
                    </CardContent>
                </Card>

                <SyncCard initial={sync} />

                <BackupsCard backups={backups} />

                <Card>
                    <CardHeader>
                        <CardTitle>Your data</CardTitle>
                        <CardDescription>
                            {counts.workspaces} workspaces, {counts.projects}{' '}
                            projects, {counts.items} items and{' '}
                            {counts.materials} materials.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="flex flex-wrap gap-3">
                        <ConfirmAction
                            icon={hasData ? RotateCcw : Database}
                            label="Load demo data"
                            title="Load the demo studio?"
                            description={
                                hasData
                                    ? `This replaces all of your workspaces, projects, items and materials with sample data. Your current data is backed up first.${synced}`
                                    : 'Adds 3 workspaces, 7 projects, 27 items and 13 materials from a sample dressmaking studio.'
                            }
                            action={api.settings.loadDemoData}
                            success="Demo data loaded."
                            destructive={hasData}
                        />
                        {hasData && (
                            <ConfirmAction
                                icon={Trash2}
                                label="Delete all data"
                                title="Delete all data?"
                                description={`Every workspace, project, item and material will be deleted. A backup is saved first, so you can restore it from Backup.${synced}`}
                                action={api.settings.eraseAll}
                                success="All data deleted."
                                destructive
                            />
                        )}
                    </CardContent>
                </Card>
            </div>
        </>
    );
}

/** A button that asks for confirmation before running its action. */
function ConfirmAction({
    icon: Icon,
    label,
    title,
    description,
    action,
    success,
    destructive = false,
}: {
    icon: typeof Database;
    label: string;
    title: string;
    description: string;
    action: () => Promise<void>;
    success: string;
    destructive?: boolean;
}) {
    const [open, setOpen] = useState(false);
    const [processing, setProcessing] = useState(false);

    const confirm = async () => {
        setProcessing(true);
        await runAction(action, { success, onSuccess: () => setOpen(false) });
        setProcessing(false);
    };

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant={destructive ? 'outline' : 'default'}>
                    <Icon /> {label}
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogTitle>{title}</DialogTitle>
                <DialogDescription>{description}</DialogDescription>
                <DialogFooter className="gap-2">
                    <DialogClose asChild>
                        <Button variant="secondary">Cancel</Button>
                    </DialogClose>
                    <Button
                        variant={destructive ? 'destructive' : 'default'}
                        disabled={processing}
                        onClick={confirm}
                    >
                        {label}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}

Settings.layout = {
    breadcrumbs: [{ title: 'Settings', href: settings() }],
};
