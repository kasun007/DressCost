import type { ReactNode } from 'react';

/** A titled block on the reports page, with an optional action on the right. */
export default function Section({
    title,
    description,
    action,
    children,
}: {
    title: string;
    description: string;
    action?: ReactNode;
    children: ReactNode;
}) {
    return (
        <section className="space-y-3">
            <div className="flex flex-wrap items-end justify-between gap-3">
                <div>
                    <h3 className="text-lg font-semibold">{title}</h3>
                    <p className="text-sm text-muted-foreground">
                        {description}
                    </p>
                </div>
                {action}
            </div>
            {children}
        </section>
    );
}

/** "12.5%", or a dash when there is no value. */
export function percent(value: number | null | undefined): string {
    return value === null || value === undefined
        ? '—'
        : `${Number(value.toFixed(1))}%`;
}

/** A small stat tile: label, big value, optional detail line. */
export function Stat({
    label,
    value,
    detail,
    tone,
}: {
    label: string;
    value: string;
    detail?: string;
    tone?: 'positive' | 'negative';
}) {
    return (
        <div className="rounded-xl border bg-card p-4 shadow-soft">
            <p className="text-sm text-muted-foreground">{label}</p>
            <p
                className={
                    'mt-1 text-2xl font-semibold tracking-tight tabular-nums ' +
                    (tone === 'positive'
                        ? 'text-positive'
                        : tone === 'negative'
                          ? 'text-destructive-foreground'
                          : '')
                }
            >
                {value}
            </p>
            {detail && (
                <p className="mt-1 text-xs text-muted-foreground">{detail}</p>
            )}
        </div>
    );
}

/** A thin share bar, for tables. */
export function ShareBar({
    share,
    color = 'var(--chart-1)',
}: {
    /** 0–100. */
    share: number;
    color?: string;
}) {
    return (
        <div className="h-1.5 w-full min-w-16 overflow-hidden rounded-full bg-muted">
            <div
                className="h-full rounded-full"
                style={{
                    width: `${Math.max(0, Math.min(100, share))}%`,
                    backgroundColor: color,
                }}
            />
        </div>
    );
}

/** A note shown above a section, e.g. what a filter does to it. */
export function Note({ children }: { children: ReactNode }) {
    return (
        <p className="rounded-lg border border-dashed bg-muted/40 px-3 py-2 text-sm text-muted-foreground">
            {children}
        </p>
    );
}
