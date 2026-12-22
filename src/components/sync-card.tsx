import { listen } from '@tauri-apps/api/event';
import {
    ArrowLeft,
    ArrowRight,
    Check,
    CircleCheck,
    Download,
    HardDrive,
    Laptop,
    Link2,
    RefreshCw,
    ShieldCheck,
    TriangleAlert,
    Unlink,
    Wifi,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { ClipboardEvent, KeyboardEvent, ReactNode } from 'react';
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
import { Spinner } from '@/components/ui/spinner';
import { api } from '@/lib/api';
import { refreshAuth } from '@/lib/auth';
import { LOCALE } from '@/lib/locale';
import { router } from '@/lib/router';
import { cn } from '@/lib/utils';
import type { JoinableMac, SyncParts, SyncPeer, SyncStatus } from '@/types';

const message = (error: unknown) =>
    error instanceof Error ? error.message : String(error);

const time = new Intl.DateTimeFormat(LOCALE, { timeStyle: 'short' });

const ALL_PARTS: SyncParts = { costings: true, users: true, settings: true };

const PARTS: { key: keyof SyncParts; label: string; description: string }[] = [
    {
        key: 'costings',
        label: 'Costings',
        description:
            'Workspaces, projects, items, sales, and materials with their prices',
    },
    {
        key: 'users',
        label: 'Users & passwords',
        description: 'Who can sign in, and what each user may do',
    },
    {
        key: 'settings',
        label: 'Settings',
        description: 'The currency',
    },
];

/** "Costings and settings". */
function partsText(parts: SyncParts): string {
    const names = PARTS.filter((part) => parts[part.key]).map((part) =>
        part.label.toLowerCase(),
    );

    return names.length > 1
        ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`
        : (names[0] ?? 'nothing');
}

/** Checkboxes for what to sync. */
function PartsPicker({
    parts,
    onChange,
    disabled = false,
}: {
    parts: SyncParts;
    onChange: (parts: SyncParts) => void;
    disabled?: boolean;
}) {
    return (
        <fieldset className="grid gap-2" disabled={disabled}>
            {PARTS.map((part) => (
                <label
                    key={part.key}
                    className="flex cursor-pointer items-start gap-3 rounded-lg border p-3 transition-colors hover:bg-muted/50 has-checked:border-brand has-checked:bg-brand-soft/60"
                >
                    <input
                        type="checkbox"
                        className="mt-0.5 size-4 accent-[var(--brand)]"
                        checked={parts[part.key]}
                        onChange={(event) =>
                            onChange({
                                ...parts,
                                [part.key]: event.target.checked,
                            })
                        }
                    />
                    <span>
                        <span className="block text-sm font-medium">
                            {part.label}
                        </span>
                        <span className="block text-xs text-muted-foreground">
                            {part.description}
                        </span>
                    </span>
                </label>
            ))}
        </fieldset>
    );
}

/** How a Mac of the group is doing, e.g. "On this Wi-Fi · synced 3:41 pm". */
function peerState(peer: SyncPeer): string {
    if (!peer.online) {
        return 'Not on this Wi-Fi, or DressCost is closed there. It catches up when it’s back.';
    }
    if (peer.error) {
        return peer.error;
    }
    if (peer.last_synced_at) {
        const at = new Date(peer.last_synced_at.replace(' ', 'T'));

        return `On this Wi-Fi · synced ${time.format(at)}`;
    }

    return 'On this Wi-Fi';
}

type Wizard = 'choose' | 'host' | 'join';

/**
 * Syncing with the other Macs on this Wi-Fi (super admin only). Before
 * syncing: what it does and a guided setup. After: whether the Macs are in
 * sync, each Mac's state, what this Mac syncs, and the actions.
 */
export default function SyncCard({ initial }: { initial: SyncStatus }) {
    const [status, setStatus] = useState(initial);
    const [wizard, setWizard] = useState<Wizard | null>(null);
    const [leaving, setLeaving] = useState(false);

    // Keep the state fresh while Settings is open.
    useEffect(() => {
        const refresh = () =>
            api.sync
                .status()
                .then(setStatus)
                .catch(() => {});
        const timer = window.setInterval(refresh, 3000);
        const stop = listen('sync://status', refresh);

        return () => {
            window.clearInterval(timer);
            void stop.then((unlisten) => unlisten());
        };
    }, []);

    const refreshNow = () =>
        api.sync
            .status()
            .then(setStatus)
            .catch(() => {});

    const syncNow = () =>
        api.sync
            .now()
            .then(() => toast.success('Syncing with your other Macs…'))
            .catch((error) => toast.error(message(error)));

    const changeParts = async (parts: SyncParts) => {
        if (!Object.values(parts).some(Boolean)) {
            toast.error('Choose at least one thing to sync.', {
                description: 'To stop completely, stop syncing on this Mac.',
            });

            return;
        }

        setStatus({ ...status, parts });

        try {
            await api.sync.setParts(parts);
            toast.success(`This Mac now syncs ${partsText(parts)}.`);
        } catch (error) {
            toast.error(message(error));
            void refreshNow();
        }
    };

    const leave = async () => {
        try {
            await api.sync.leave();
            await refreshNow();
            setLeaving(false);
            toast.success('This Mac no longer syncs.', {
                description: 'Its data stays as it is.',
            });
        } catch (error) {
            toast.error(message(error));
        }
    };

    const online = status.peers.filter((peer) => peer.online && !peer.error);

    return (
        <Card>
            <CardHeader>
                <CardTitle>Sync with other Macs</CardTitle>
                <CardDescription>
                    Keep DressCost the same on your Macs on this Wi-Fi. A change
                    on one shows up on the others within seconds, both ways. No
                    internet or server needed.
                </CardDescription>
            </CardHeader>
            <CardContent className="space-y-5">
                {status.enabled ? (
                    <>
                        <div
                            className={cn(
                                'flex items-start gap-3 rounded-xl border p-4',
                                online.length > 0
                                    ? 'border-positive/30 bg-positive-soft/60'
                                    : 'bg-muted/50',
                            )}
                        >
                            {online.length > 0 ? (
                                <CircleCheck className="mt-0.5 size-5 shrink-0 text-positive" />
                            ) : (
                                <Wifi className="mt-0.5 size-5 shrink-0 text-muted-foreground" />
                            )}
                            <div>
                                <p className="font-medium">
                                    {online.length > 0
                                        ? `In sync with ${online.map((p) => p.name).join(', ')}`
                                        : status.peers.length > 0
                                          ? 'Waiting for your other Mac'
                                          : 'Syncing is on'}
                                </p>
                                <p className="text-sm text-muted-foreground">
                                    {online.length > 0
                                        ? 'Changes on either Mac show up on the other within a few seconds.'
                                        : status.peers.length > 0
                                          ? 'Open DressCost on it, on this Wi-Fi. It catches up by itself.'
                                          : 'No other Mac has joined yet. Use Add another Mac.'}
                                </p>
                            </div>
                        </div>

                        <div className="divide-y rounded-xl border">
                            <MacRow
                                name={`${status.device_name} (this Mac)`}
                                state="Syncing is on"
                                online
                            />
                            {status.peers.map((peer) => (
                                <MacRow
                                    key={peer.id}
                                    name={peer.name}
                                    state={peerState(peer)}
                                    online={peer.online}
                                    problem={peer.online && !!peer.error}
                                />
                            ))}
                        </div>

                        <div className="flex flex-wrap gap-3">
                            <Button variant="outline" onClick={syncNow}>
                                <RefreshCw /> Sync now
                            </Button>
                            <Button
                                variant="outline"
                                onClick={() => setWizard('host')}
                            >
                                <Link2 /> Add another Mac
                            </Button>
                            <Button
                                variant="ghost"
                                onClick={() => setLeaving(true)}
                            >
                                <Unlink /> Stop syncing on this Mac
                            </Button>
                        </div>

                        <details className="group rounded-xl border p-4">
                            <summary className="cursor-pointer list-none text-sm font-medium">
                                What this Mac syncs:{' '}
                                <span className="font-normal text-muted-foreground">
                                    {partsText(status.parts)}
                                </span>
                                <span className="ml-2 text-xs text-brand-text group-open:hidden">
                                    Change
                                </span>
                            </summary>
                            <div className="mt-3 space-y-2">
                                <p className="text-xs text-muted-foreground">
                                    Anything not ticked stays separate on each
                                    Mac. Macs sync only what both have ticked.
                                </p>
                                <PartsPicker
                                    parts={status.parts}
                                    onChange={changeParts}
                                />
                            </div>
                        </details>
                    </>
                ) : (
                    <div className="space-y-5 rounded-xl border bg-muted/30 p-5">
                        <div className="flex items-center justify-center gap-3 text-muted-foreground">
                            <Laptop className="size-8" />
                            <span className="flex items-center gap-1">
                                <span className="size-1.5 rounded-full bg-brand" />
                                <Wifi className="size-5 text-brand-text" />
                                <span className="size-1.5 rounded-full bg-brand" />
                            </span>
                            <Laptop className="size-8" />
                        </div>
                        <ol className="grid gap-3 sm:grid-cols-3">
                            {[
                                'Open DressCost on both Macs, on the same Wi-Fi.',
                                'On the Mac with your data, choose Set up sync → This Mac has my data. It shows a code.',
                                'On the other Mac, choose Set up sync → This is the new Mac, and type the code.',
                            ].map((text, index) => (
                                <li
                                    key={index}
                                    className="flex gap-3 rounded-lg bg-card p-3 text-sm shadow-soft"
                                >
                                    <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-brand text-xs font-semibold text-brand-foreground">
                                        {index + 1}
                                    </span>
                                    <span>{text}</span>
                                </li>
                            ))}
                        </ol>
                        <div className="flex justify-center">
                            <Button
                                size="lg"
                                onClick={() => setWizard('choose')}
                            >
                                <Link2 /> Set up sync…
                            </Button>
                        </div>
                    </div>
                )}
            </CardContent>

            {wizard && (
                <SetupWizard
                    start={wizard}
                    deviceName={status.device_name}
                    onClose={() => {
                        setWizard(null);
                        void refreshNow();
                    }}
                />
            )}

            <Dialog open={leaving} onOpenChange={setLeaving}>
                <DialogContent>
                    <DialogTitle>Stop syncing on this Mac?</DialogTitle>
                    <DialogDescription>
                        Changes here won’t reach your other Macs any more, and
                        theirs won’t reach this one. Everything on this Mac
                        stays as it is. To sync again, set up sync again.
                    </DialogDescription>
                    <DialogFooter className="gap-2">
                        <DialogClose asChild>
                            <Button variant="secondary">Cancel</Button>
                        </DialogClose>
                        <Button variant="destructive" onClick={leave}>
                            Stop syncing
                        </Button>
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </Card>
    );
}

function MacRow({
    name,
    state,
    online,
    problem = false,
}: {
    name: string;
    state: string;
    online: boolean;
    problem?: boolean;
}) {
    return (
        <div className="flex items-center gap-3 p-3 md:px-4">
            <div className="relative">
                <Laptop className="size-5 text-muted-foreground" />
                <span
                    className={cn(
                        'absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full ring-2 ring-card',
                        problem
                            ? 'bg-warning'
                            : online
                              ? 'bg-positive'
                              : 'bg-muted-foreground/40',
                    )}
                />
            </div>
            <div className="min-w-0">
                <p className="font-medium break-words">{name}</p>
                <p className="text-sm text-muted-foreground">{state}</p>
            </div>
        </div>
    );
}

/** "Step 2 of 3" as dots with labels. */
function Steps({ steps, current }: { steps: string[]; current: number }) {
    return (
        <ol className="flex items-center gap-2 text-xs" aria-label="Steps">
            {steps.map((label, index) => (
                <li key={label} className="flex items-center gap-2">
                    {index > 0 && <span className="h-px w-5 bg-border" />}
                    <span
                        className={cn(
                            'flex size-5 items-center justify-center rounded-full border text-[10px] font-semibold',
                            index < current &&
                                'border-brand bg-brand text-brand-foreground',
                            index === current && 'border-brand text-brand-text',
                            index > current && 'text-muted-foreground',
                        )}
                        aria-current={index === current ? 'step' : undefined}
                    >
                        {index < current ? (
                            <Check className="size-3" />
                        ) : (
                            index + 1
                        )}
                    </span>
                    <span
                        className={cn(
                            index === current
                                ? 'font-medium text-foreground'
                                : 'text-muted-foreground',
                        )}
                    >
                        {label}
                    </span>
                </li>
            ))}
        </ol>
    );
}

/** A big choice button with an icon, a title and a line of help. */
function Choice({
    icon: Icon,
    title,
    help,
    onClick,
}: {
    icon: LucideIcon;
    title: string;
    help: string;
    onClick: () => void;
}) {
    return (
        <button
            type="button"
            onClick={onClick}
            className="group flex w-full items-center gap-4 rounded-xl border bg-card p-4 text-left transition hover:border-brand hover:shadow-lift focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
        >
            <span className="flex size-11 shrink-0 items-center justify-center rounded-xl bg-brand-soft text-brand-text">
                <Icon className="size-5" />
            </span>
            <span className="min-w-0 flex-1">
                <span className="block font-semibold">{title}</span>
                <span className="block text-sm text-muted-foreground">
                    {help}
                </span>
            </span>
            <ArrowRight className="size-4 text-muted-foreground transition group-hover:translate-x-0.5 group-hover:text-foreground" />
        </button>
    );
}

/** A finished step: a big tick, a title and what happens now. */
function Success({ title, children }: { title: string; children: ReactNode }) {
    return (
        <div className="flex flex-col items-center gap-3 py-4 text-center">
            <span className="flex size-14 items-center justify-center rounded-full bg-positive-soft text-positive">
                <Check className="size-7" />
            </span>
            <p className="text-lg font-semibold">{title}</p>
            <div className="text-sm text-muted-foreground">{children}</div>
        </div>
    );
}

/**
 * The guided setup: which Mac this is, then either showing a code (the Mac
 * with the data) or finding that Mac and typing its code (the new Mac).
 */
function SetupWizard({
    start,
    deviceName,
    onClose,
}: {
    start: Wizard;
    deviceName: string;
    onClose: () => void;
}) {
    const [step, setStep] = useState<Wizard>(start);
    // While joining, closing must wait (the data is being replaced).
    const [locked, setLocked] = useState(false);

    return (
        <Dialog open onOpenChange={(open) => !open && !locked && onClose()}>
            <DialogContent className="sm:max-w-lg">
                {step === 'choose' && (
                    <>
                        <DialogTitle>Set up sync</DialogTitle>
                        <Steps
                            steps={['Which Mac', 'Code', 'Done']}
                            current={0}
                        />
                        <DialogDescription>
                            Do this on both Macs, with DressCost open on the
                            same Wi-Fi. Which Mac is this?
                        </DialogDescription>
                        <div className="space-y-3">
                            <Choice
                                icon={HardDrive}
                                title="This Mac has my data"
                                help="Usually the Mac you’ve been using. It shows a code for the other Mac."
                                onClick={() => setStep('host')}
                            />
                            <Choice
                                icon={Download}
                                title="This is the new Mac"
                                help="It gets everything from the Mac with your data. Its own data is backed up, then replaced."
                                onClick={() => setStep('join')}
                            />
                        </div>
                    </>
                )}
                {step === 'host' && (
                    <HostStep
                        deviceName={deviceName}
                        onBack={
                            start === 'choose'
                                ? () => setStep('choose')
                                : undefined
                        }
                        onClose={onClose}
                    />
                )}
                {step === 'join' && (
                    <JoinStep
                        onBack={() => setStep('choose')}
                        onClose={onClose}
                        onLock={setLocked}
                    />
                )}
            </DialogContent>
        </Dialog>
    );
}

/** On the Mac with the data: show a code until another Mac joins. */
function HostStep({
    deviceName,
    onBack,
    onClose,
}: {
    deviceName: string;
    onBack?: () => void;
    onClose: () => void;
}) {
    const [code, setCode] = useState<string | null>(null);
    const [secondsLeft, setSecondsLeft] = useState(300);
    const [joined, setJoined] = useState<string | null>(null);
    const [attempt, setAttempt] = useState(0);

    useEffect(() => {
        let closed = false;
        setCode(null);
        setSecondsLeft(300);
        api.sync
            .startPairing()
            .then((code) => !closed && setCode(code))
            .catch((error) => toast.error(message(error)));
        const stopJoined = listen<{ name: string }>('sync://joined', (event) =>
            setJoined(event.payload.name),
        );
        const timer = window.setInterval(
            () => setSecondsLeft((s) => Math.max(0, s - 1)),
            1000,
        );

        return () => {
            closed = true;
            window.clearInterval(timer);
            void stopJoined.then((unlisten) => unlisten());
            void api.sync.stopPairing().catch(() => {});
        };
    }, [attempt]);

    if (joined) {
        return (
            <>
                <DialogTitle className="sr-only">Joined</DialogTitle>
                <Steps steps={['Which Mac', 'Code', 'Done']} current={2} />
                <Success title={`${joined} joined`}>
                    Your Macs are now in sync. A change on either one shows up
                    on the other within a few seconds.
                </Success>
                <DialogFooter>
                    <Button onClick={onClose}>Done</Button>
                </DialogFooter>
            </>
        );
    }

    const expired = secondsLeft === 0;

    return (
        <>
            <DialogTitle>Show this code on the other Mac</DialogTitle>
            <Steps steps={['Which Mac', 'Code', 'Done']} current={1} />

            <div className="rounded-xl bg-muted/60 p-5 text-center">
                {code ? (
                    <div
                        className={cn(
                            'flex justify-center gap-1.5',
                            expired && 'opacity-40',
                        )}
                        aria-label={`Code ${code.split('').join(' ')}`}
                    >
                        {code.split('').map((digit, index) => (
                            <span
                                key={index}
                                className={cn(
                                    'flex h-14 w-11 items-center justify-center rounded-lg border bg-card text-3xl font-semibold tabular-nums shadow-soft',
                                    index === 3 && 'ml-3',
                                )}
                            >
                                {digit}
                            </span>
                        ))}
                    </div>
                ) : (
                    <Spinner className="mx-auto" />
                )}
                <p className="mt-3 text-sm text-muted-foreground">
                    {expired ? (
                        <>
                            This code has expired.{' '}
                            <button
                                type="button"
                                className="font-medium text-brand-text hover:underline"
                                onClick={() => setAttempt(attempt + 1)}
                            >
                                Get a new code
                            </button>
                        </>
                    ) : (
                        `Works for ${Math.floor(secondsLeft / 60)}:${String(secondsLeft % 60).padStart(2, '0')}, once.`
                    )}
                </p>
            </div>

            <ul className="space-y-2 text-sm">
                <li className="flex items-center gap-2">
                    <Check className="size-4 text-positive" />
                    Visible on this Wi-Fi as{' '}
                    <span className="font-medium">{deviceName}</span>
                </li>
                <li className="flex items-center gap-2">
                    {expired ? (
                        <TriangleAlert className="size-4 text-warning" />
                    ) : (
                        <Spinner className="size-4" />
                    )}
                    {expired
                        ? 'The code expired before a Mac joined'
                        : 'Waiting for the other Mac to join…'}
                </li>
            </ul>

            <div className="rounded-xl border p-4 text-sm">
                <p className="mb-2 font-medium">On the other Mac:</p>
                <ol className="list-decimal space-y-1 pl-5 text-muted-foreground">
                    <li>Open DressCost → Settings → Sync with other Macs</li>
                    <li>Choose Set up sync → This is the new Mac</li>
                    <li>
                        Pick{' '}
                        <span className="font-medium text-foreground">
                            {deviceName}
                        </span>{' '}
                        and type the code above
                    </li>
                </ol>
            </div>

            <DialogFooter className="gap-2 sm:justify-between">
                {onBack ? (
                    <Button variant="ghost" onClick={onBack}>
                        <ArrowLeft /> Back
                    </Button>
                ) : (
                    <span />
                )}
                <Button variant="secondary" onClick={onClose}>
                    Cancel
                </Button>
            </DialogFooter>
        </>
    );
}

/** Six boxes for the 6-digit code; typing moves on, pasting fills them all. */
function CodeInput({
    value,
    onChange,
    disabled,
    invalid,
}: {
    value: string;
    onChange: (code: string) => void;
    disabled?: boolean;
    invalid?: boolean;
}) {
    const boxes = useRef<(HTMLInputElement | null)[]>([]);
    const digits = value.padEnd(6, ' ').slice(0, 6).split('');

    const setAt = (index: number, digit: string) => {
        const next = digits.slice();
        next[index] = digit || ' ';
        onChange(next.join('').replace(/\s+$/, '').replace(/\s/g, ''));
    };

    const onPaste = (event: ClipboardEvent<HTMLInputElement>) => {
        const pasted = event.clipboardData.getData('text').replace(/\D/g, '');
        if (pasted) {
            event.preventDefault();
            onChange(pasted.slice(0, 6));
            boxes.current[Math.min(pasted.length, 5)]?.focus();
        }
    };

    const onKeyDown = (
        index: number,
        event: KeyboardEvent<HTMLInputElement>,
    ) => {
        if (event.key === 'Backspace' && digits[index] === ' ' && index > 0) {
            boxes.current[index - 1]?.focus();
        }
        if (event.key === 'ArrowLeft' && index > 0) {
            boxes.current[index - 1]?.focus();
        }
        if (event.key === 'ArrowRight' && index < 5) {
            boxes.current[index + 1]?.focus();
        }
    };

    return (
        <div
            className="flex justify-center gap-1.5"
            role="group"
            aria-label="6-digit code"
        >
            {digits.map((digit, index) => (
                <input
                    key={index}
                    ref={(element) => {
                        boxes.current[index] = element;
                    }}
                    value={digit.trim()}
                    onChange={(event) => {
                        const typed = event.target.value
                            .replace(/\D/g, '')
                            .slice(-1);
                        setAt(index, typed);
                        if (typed && index < 5) {
                            boxes.current[index + 1]?.focus();
                        }
                    }}
                    onKeyDown={(event) => onKeyDown(index, event)}
                    onPaste={onPaste}
                    disabled={disabled}
                    autoFocus={index === 0}
                    inputMode="numeric"
                    autoComplete={index === 0 ? 'one-time-code' : 'off'}
                    maxLength={1}
                    aria-label={`Digit ${index + 1}`}
                    aria-invalid={invalid || undefined}
                    className={cn(
                        'h-14 w-11 rounded-lg border bg-card text-center text-2xl font-semibold tabular-nums shadow-soft outline-none focus:border-brand focus:ring-2 focus:ring-brand/30 disabled:opacity-50',
                        index === 3 && 'ml-3',
                        invalid && 'border-destructive',
                    )}
                />
            ))}
        </div>
    );
}

/** On the new Mac: find the Mac showing a code, type it, and join. */
function JoinStep({
    onBack,
    onClose,
    onLock,
}: {
    onBack: () => void;
    onClose: () => void;
    onLock: (locked: boolean) => void;
}) {
    const [macs, setMacs] = useState<JoinableMac[]>([]);
    const [searching, setSearching] = useState(0);
    const [chosen, setChosen] = useState<JoinableMac | null>(null);
    const [code, setCode] = useState('');
    const [parts, setParts] = useState<SyncParts>(ALL_PARTS);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [done, setDone] = useState<{
        name: string;
        signed_out: boolean;
    } | null>(null);

    // Look for Macs showing a code every 1.5 seconds; count the seconds, so
    // help appears if nothing turns up.
    useEffect(() => {
        if (chosen) {
            return;
        }
        const look = () =>
            api.sync
                .discover()
                .then(setMacs)
                .catch((error) => setError(message(error)));
        void look();
        const timer = window.setInterval(() => {
            void look();
            setSearching((s) => s + 1.5);
        }, 1500);

        return () => window.clearInterval(timer);
    }, [chosen]);

    const join = async () => {
        if (!chosen) {
            return;
        }

        setBusy(true);
        setError(null);
        onLock(true);

        try {
            setDone(await api.sync.join(chosen.id, code, parts));
        } catch (failure) {
            setError(message(failure));
            setCode('');
        } finally {
            setBusy(false);
            onLock(false);
        }
    };

    const finish = () => {
        onClose();
        if (done?.signed_out) {
            history.replaceState(null, '', '#/dashboard');
            refreshAuth();
        } else {
            router.reload();
        }
    };

    if (done) {
        return (
            <>
                <DialogTitle className="sr-only">Joined</DialogTitle>
                <Steps steps={['Which Mac', 'Code', 'Done']} current={2} />
                <Success title={`Joined ${done.name}`}>
                    This Mac now syncs {partsText(parts)} with {done.name}.
                    {done.signed_out &&
                        ` Sign in with a username and password from ${done.name}.`}
                </Success>
                <DialogFooter>
                    <Button onClick={finish}>
                        {done.signed_out ? 'Go to sign in' : 'Done'}
                    </Button>
                </DialogFooter>
            </>
        );
    }

    if (!chosen) {
        return (
            <>
                <DialogTitle>Find the Mac with your data</DialogTitle>
                <Steps steps={['Which Mac', 'Code', 'Done']} current={1} />
                <DialogDescription>
                    On that Mac, choose Set up sync → This Mac has my data. It
                    appears here; click it.
                </DialogDescription>

                <div className="divide-y rounded-xl border">
                    {macs.map((mac) => (
                        <button
                            key={mac.id}
                            type="button"
                            onClick={() => {
                                setChosen(mac);
                                setError(null);
                            }}
                            className="group flex w-full items-center gap-3 p-4 text-left transition-colors hover:bg-muted"
                        >
                            <span className="flex size-10 items-center justify-center rounded-lg bg-brand-soft text-brand-text">
                                <Laptop className="size-5" />
                            </span>
                            <span className="min-w-0 flex-1">
                                <span className="block font-medium break-words">
                                    {mac.name}
                                </span>
                                <span className="block text-xs text-muted-foreground">
                                    Showing a code · on this Wi-Fi
                                </span>
                            </span>
                            <ArrowRight className="size-4 text-muted-foreground group-hover:text-foreground" />
                        </button>
                    ))}
                    {macs.length === 0 && (
                        <div className="flex items-center gap-3 p-4 text-sm text-muted-foreground">
                            <Spinner /> Looking for Macs on this Wi-Fi…
                        </div>
                    )}
                </div>

                {macs.length === 0 && searching >= 8 && (
                    <div className="rounded-xl border border-warning/40 bg-warning/5 p-4 text-sm">
                        <p className="mb-2 flex items-center gap-2 font-medium">
                            <TriangleAlert className="size-4 text-warning" />
                            Not finding it? Check that:
                        </p>
                        <ul className="list-disc space-y-1 pl-5 text-muted-foreground">
                            <li>Both Macs are on the same Wi-Fi network.</li>
                            <li>
                                The other Mac is showing a code (Set up sync →
                                This Mac has my data).
                            </li>
                            <li>
                                DressCost may use the local network on both
                                Macs: System Settings → Privacy &amp; Security →
                                Local Network → DressCost on.
                            </li>
                            <li>
                                Both Macs have the same, latest version of
                                DressCost.
                            </li>
                            <li>
                                Guest or office Wi-Fi can block Macs from seeing
                                each other; a home or shop Wi-Fi works.
                            </li>
                        </ul>
                    </div>
                )}
                {error && (
                    <p className="text-sm text-destructive-foreground">
                        {error}
                    </p>
                )}

                <DialogFooter className="gap-2 sm:justify-between">
                    <Button variant="ghost" onClick={onBack}>
                        <ArrowLeft /> Back
                    </Button>
                    <Button variant="secondary" onClick={onClose}>
                        Cancel
                    </Button>
                </DialogFooter>
            </>
        );
    }

    const nothing = !Object.values(parts).some(Boolean);

    return (
        <form
            className="space-y-4"
            onSubmit={(event) => {
                event.preventDefault();
                void join();
            }}
        >
            <DialogTitle>Type the code shown on {chosen.name}</DialogTitle>
            <Steps steps={['Which Mac', 'Code', 'Done']} current={1} />

            <CodeInput
                value={code}
                onChange={(next) => {
                    setCode(next);
                    setError(null);
                }}
                disabled={busy}
                invalid={!!error}
            />
            {error && (
                <p
                    className="text-center text-sm text-destructive-foreground"
                    role="alert"
                >
                    {error}
                </p>
            )}

            <div className="flex gap-3 rounded-xl border bg-muted/40 p-4 text-sm">
                <ShieldCheck className="mt-0.5 size-5 shrink-0 text-brand-text" />
                <p className="text-muted-foreground">
                    This Mac’s{' '}
                    <span className="font-medium text-foreground">
                        {partsText(parts)}
                    </span>{' '}
                    will be replaced with {chosen.name}’s. A backup of this Mac
                    is saved first.
                    {parts.users &&
                        ` Afterwards, sign in with a username and password from ${chosen.name}.`}
                </p>
            </div>

            <details className="rounded-xl border p-4">
                <summary className="cursor-pointer list-none text-sm font-medium">
                    What to sync:{' '}
                    <span className="font-normal text-muted-foreground">
                        {partsText(parts)}
                    </span>
                    <span className="ml-2 text-xs text-brand-text">Change</span>
                </summary>
                <div className="mt-3">
                    <PartsPicker
                        parts={parts}
                        onChange={setParts}
                        disabled={busy}
                    />
                </div>
            </details>

            <DialogFooter className="gap-2 sm:justify-between">
                <Button
                    type="button"
                    variant="ghost"
                    disabled={busy}
                    onClick={() => {
                        setChosen(null);
                        setCode('');
                        setError(null);
                    }}
                >
                    <ArrowLeft /> Back
                </Button>
                <Button
                    type="submit"
                    disabled={busy || code.length !== 6 || nothing}
                >
                    {busy ? (
                        <>
                            <Spinner /> Connecting…
                        </>
                    ) : (
                        <>Join {chosen.name}</>
                    )}
                </Button>
            </DialogFooter>
        </form>
    );
}
