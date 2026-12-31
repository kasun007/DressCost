import type { LucideIcon } from 'lucide-react';
import type { CSSProperties, ReactNode } from 'react';
import {
    Card,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { Link } from '@/lib/router';

import { accentAt, tint, TONES } from '@/lib/tones';
import type { Tone } from '@/lib/tones';

/** The colour a kind of value always wears, e.g. items are always green. */
export type StatTone = Tone;

export type Stat = {
    label: string;
    value: string;
    icon: LucideIcon;
    tone: StatTone;
    /** A line under the value, e.g. "34% sold · 57 left". */
    detail?: string;
    /** A 0–100 bar under the value, e.g. the share sold. */
    progress?: number;
};

type Props = {
    href: string;
    name: string;
    description?: string | null;
    /** The card's place in its list; picks its accent colour. */
    index: number;
    stats: Stat[];
    /** A button in the top-right corner, e.g. Rename (kept outside the link). */
    action?: ReactNode;
};

/**
 * A clickable summary card, used for both workspaces and projects. Each card
 * has an accent colour (a top stripe and its initial), taken in list order
 * from the chart colours; each value has a coloured icon for its kind. The
 * values themselves stay in the text colour, so they read well in both themes.
 */
export default function SummaryCard({
    href,
    name,
    description,
    index,
    stats,
    action,
}: Props) {
    const accent = accentAt(index);

    return (
        <div className="relative h-full">
            <Link
                href={href}
                className="block h-full rounded-xl transition duration-200 hover:-translate-y-0.5 hover:shadow-lift focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none motion-reduce:hover:translate-y-0"
            >
                <Card
                    className="relative h-full overflow-hidden"
                    style={{ '--accent': accent } as CSSProperties}
                >
                    <span
                        aria-hidden
                        className="absolute inset-x-0 top-0 h-1 bg-[var(--accent)]"
                    />
                    <CardHeader className="flex flex-row items-start gap-3">
                        <span
                            aria-hidden
                            className="flex size-10 shrink-0 items-center justify-center rounded-xl text-base font-semibold text-[var(--accent)]"
                            style={{ backgroundColor: tint(accent, 14) }}
                        >
                            {name.trim().charAt(0).toUpperCase()}
                        </span>
                        <div
                            className={
                                'min-w-0 space-y-1' + (action ? ' pr-8' : '')
                            }
                        >
                            <CardTitle className="leading-snug break-words">
                                {name}
                            </CardTitle>
                            {description && (
                                <CardDescription className="break-words whitespace-pre-line">
                                    {description}
                                </CardDescription>
                            )}
                        </div>
                    </CardHeader>
                    <CardContent className="mt-auto">
                        <dl
                            className="grid gap-2"
                            style={{
                                // As many tiles a row as fit; a long value moves its tile down.
                                gridTemplateColumns:
                                    'repeat(auto-fit, minmax(9.5rem, 1fr))',
                            }}
                        >
                            {stats.map(
                                ({
                                    label,
                                    value,
                                    icon: Icon,
                                    tone,
                                    detail,
                                    progress,
                                }) => (
                                    <div
                                        key={label}
                                        className="flex items-center gap-2.5 rounded-lg border bg-background/60 p-2.5"
                                    >
                                        <span
                                            aria-hidden
                                            className="flex size-8 shrink-0 items-center justify-center rounded-lg"
                                            style={{
                                                backgroundColor: tint(
                                                    TONES[tone],
                                                    15,
                                                ),
                                                color: TONES[tone],
                                            }}
                                        >
                                            <Icon className="size-4" />
                                        </span>
                                        <div className="min-w-0 flex-1">
                                            <dt className="text-xs text-muted-foreground">
                                                {label}
                                            </dt>
                                            <dd className="font-semibold break-words tabular-nums">
                                                {value}
                                            </dd>
                                            {detail && (
                                                <dd className="text-xs text-muted-foreground tabular-nums">
                                                    {detail}
                                                </dd>
                                            )}
                                            {progress !== undefined && (
                                                <dd
                                                    aria-hidden
                                                    className="mt-1 h-1.5 overflow-hidden rounded-full bg-muted"
                                                >
                                                    <span
                                                        className="block h-full rounded-full"
                                                        style={{
                                                            width: `${Math.min(100, Math.max(0, progress))}%`,
                                                            backgroundColor:
                                                                TONES[tone],
                                                        }}
                                                    />
                                                </dd>
                                            )}
                                        </div>
                                    </div>
                                ),
                            )}
                        </dl>
                    </CardContent>
                </Card>
            </Link>
            {action && <div className="absolute top-3 right-3">{action}</div>}
        </div>
    );
}
