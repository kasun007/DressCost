import { ChevronRight, FolderKanban, Shirt } from 'lucide-react';
import type { CSSProperties } from 'react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useMoney } from '@/hooks/use-money';
import { buildSeries } from '@/lib/chart-series';
import { formatDate } from '@/lib/dates';
import { toLabel } from '@/lib/labels';
import { accentAt, tint } from '@/lib/tones';
import { cn } from '@/lib/utils';
import type { CategoryTotal, ReportLevel, ReportNode } from '@/types';

type Props = {
    nodes: ReportNode[];
    /** Every costing type in fixed order, so colours match the charts. */
    categories: string[];
    /** Focus the report on a workspace or project. */
    onFocus: (kind: ReportLevel, id: number) => void;
};

const plural = (count: number, word: string) =>
    `${count} ${word}${count === 1 ? '' : 's'}`;

const percent = (value: number) => `${Math.round(value * 100)}%`;

/**
 * Where the money goes, as cards: each workspace (or project, at a deeper
 * level) in its own colour with its cost, its share of everything shown and
 * what its cost is made of; open one for its projects and their items.
 */
export default function ProjectTreeTable({
    nodes,
    categories,
    onFocus,
}: Props) {
    const money = useMoney();
    const keyOf = (node: ReportNode) => `${node.kind}-${node.id}`;
    const allKeys = (list: ReportNode[]): string[] =>
        list.flatMap((node) => [keyOf(node), ...allKeys(node.children)]);
    const [open, setOpen] = useState<Set<string>>(
        () => new Set(nodes.map(keyOf)),
    );
    const total = nodes.reduce((sum, node) => sum + node.total_cost, 0);
    const items = nodes.reduce((sum, node) => sum + node.items_count, 0);
    const { keyOf: seriesKeyOf, series } = buildSeries(categories);
    const colorOf = (name: string) =>
        series.find((s) => s.key === seriesKeyOf(name))?.color ??
        'var(--muted-foreground)';
    const share = (amount: number, whole: number) =>
        whole > 0 ? amount / whole : 0;

    const toggle = (key: string) =>
        setOpen((current) => {
            const next = new Set(current);
            if (next.has(key)) {
                next.delete(key);
            } else {
                next.add(key);
            }

            return next;
        });

    /** The costing types a cost is made of, as one bar with labels. */
    const madeOf = (parts: CategoryTotal[], whole: number) => {
        if (whole <= 0 || parts.length === 0) {
            return null;
        }
        const shown = parts.slice(0, 4);
        const rest = parts.slice(4).reduce((sum, p) => sum + p.amount, 0);

        return (
            <div className="space-y-1.5">
                <div
                    className="flex h-2 w-full overflow-hidden rounded-full bg-muted"
                    role="img"
                    aria-label={parts
                        .map((p) => `${p.name} ${percent(p.amount / whole)}`)
                        .join(', ')}
                >
                    {shown.map((part) => (
                        <span
                            key={part.name}
                            className="h-full border-r-2 border-card last:border-r-0"
                            style={{
                                width: `${(part.amount / whole) * 100}%`,
                                backgroundColor: colorOf(part.name),
                            }}
                        />
                    ))}
                    {rest > 0 && (
                        <span
                            className="h-full bg-muted-foreground/40"
                            style={{ width: `${(rest / whole) * 100}%` }}
                        />
                    )}
                </div>
                <ul className="flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-muted-foreground">
                    {shown.map((part) => (
                        <li
                            key={part.name}
                            className="flex items-center gap-1.5"
                        >
                            <span
                                aria-hidden
                                className="size-2 rounded-full"
                                style={{ backgroundColor: colorOf(part.name) }}
                            />
                            {part.name}{' '}
                            <span className="font-medium text-foreground tabular-nums">
                                {percent(part.amount / whole)}
                            </span>
                        </li>
                    ))}
                    {rest > 0 && <li>Other {percent(rest / whole)}</li>}
                </ul>
            </div>
        );
    };

    /**
     * Cost, its share of the group it is in (`whole`, named by `of`) in big
     * type, and a thick bar in the row's colour.
     */
    const figures = (
        amount: number,
        strong: boolean,
        whole: number,
        of: string,
    ) => (
        <div className="w-full shrink-0 space-y-1.5 sm:w-56">
            <div className="flex items-baseline justify-between gap-3">
                <span
                    className={cn(
                        'tabular-nums',
                        strong ? 'text-base font-semibold' : 'font-medium',
                    )}
                >
                    {money(amount)}
                </span>
                <span
                    className={cn(
                        'tabular-nums',
                        strong
                            ? 'text-lg font-semibold'
                            : 'text-sm font-semibold text-muted-foreground',
                    )}
                >
                    {percent(share(amount, whole))}
                    <span className="ml-1 text-xs font-normal text-muted-foreground">
                        of {of}
                    </span>
                </span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
                <div
                    className="h-full rounded-full bg-[var(--accent)]"
                    style={{
                        width: `${share(amount, whole) * 100}%`,
                        opacity: strong ? 1 : 0.6,
                    }}
                />
            </div>
        </div>
    );

    /** An open workspace's or project's items, one per line. */
    const renderItems = (node: ReportNode) => (
        <ul className="ml-6 divide-y border-t border-l-2 border-l-[var(--accent)]/30">
            {node.items.map((item) => (
                <li
                    key={`i${item.id}`}
                    className="flex flex-col gap-2 px-3 py-2.5 sm:flex-row sm:items-center"
                >
                    <div className="flex min-w-0 flex-1 items-start gap-2">
                        <Shirt className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
                        <div className="min-w-0">
                            <p className="text-sm font-medium break-words">
                                {item.name}
                            </p>
                            <p className="text-xs text-muted-foreground">
                                {toLabel(item.type)} · saved{' '}
                                {formatDate(item.saved_on)}
                            </p>
                        </div>
                    </div>
                    {figures(
                        item.total_cost,
                        false,
                        node.total_cost,
                        node.kind === 'project' ? 'project' : 'workspace',
                    )}
                </li>
            ))}
        </ul>
    );

    const renderProject = (node: ReportNode, parent: ReportNode) => {
        const key = keyOf(node);
        const isOpen = open.has(key);
        const canOpen = node.items.length > 0 || node.children.length > 0;

        return (
            <div key={key} className="rounded-lg border bg-background/60">
                <div className="flex flex-col gap-3 p-3 sm:flex-row sm:items-start">
                    <div className="flex min-w-0 flex-1 items-start gap-2">
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-7 shrink-0"
                            disabled={!canOpen}
                            aria-expanded={isOpen}
                            aria-label={`${isOpen ? 'Hide' : 'Show'} the items of ${node.name}`}
                            onClick={() => toggle(key)}
                        >
                            <ChevronRight
                                className={cn(
                                    'size-4 transition-transform',
                                    isOpen && 'rotate-90',
                                )}
                            />
                        </Button>
                        <FolderKanban className="mt-1 size-4 shrink-0 text-[var(--accent)]" />
                        <div className="min-w-0 flex-1 space-y-2">
                            <div>
                                <button
                                    type="button"
                                    onClick={() => onFocus(node.kind, node.id)}
                                    className="text-left font-medium break-words underline-offset-4 hover:text-brand-text hover:underline"
                                    title={`Show the report for ${node.name}`}
                                >
                                    {node.name}
                                </button>
                                <p className="text-xs text-muted-foreground">
                                    {plural(node.items_count, 'item')}
                                </p>
                            </div>
                            {madeOf(node.categories, node.total_cost)}
                        </div>
                    </div>
                    {figures(
                        node.total_cost,
                        false,
                        parent.total_cost,
                        parent.kind,
                    )}
                </div>

                {isOpen && node.children.length > 0 && (
                    <div className="space-y-2 border-t p-3 pl-6">
                        {node.children.map((child) =>
                            renderProject(child, node),
                        )}
                    </div>
                )}
                {isOpen && node.items.length > 0 && renderItems(node)}
            </div>
        );
    };

    return (
        <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2 text-sm text-muted-foreground">
                <p>
                    Each share is of the group it is in: an item of its project,
                    a project of its workspace, a workspace of all{' '}
                    <span className="font-medium text-foreground">
                        {money(total)}
                    </span>
                    . Click a name to focus the report on it.
                </p>
                <div className="flex gap-1">
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setOpen(new Set(allKeys(nodes)))}
                    >
                        Expand all
                    </Button>
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setOpen(new Set())}
                    >
                        Collapse all
                    </Button>
                </div>
            </div>

            {nodes.map((node, index) => {
                const key = keyOf(node);
                const isOpen = open.has(key);
                const accent = accentAt(index);
                const projects = node.children.length;

                return (
                    <section
                        key={key}
                        className="relative overflow-hidden rounded-xl border bg-card shadow-soft"
                        style={{ '--accent': accent } as CSSProperties}
                    >
                        <span
                            aria-hidden
                            className="absolute inset-y-0 left-0 w-1.5 bg-[var(--accent)]"
                        />
                        <div className="flex flex-col gap-4 p-4 pl-5 sm:flex-row sm:items-start">
                            <div className="flex min-w-0 flex-1 items-start gap-3">
                                <Button
                                    variant="ghost"
                                    size="icon"
                                    className="size-8 shrink-0"
                                    disabled={
                                        node.children.length === 0 &&
                                        node.items.length === 0
                                    }
                                    aria-expanded={isOpen}
                                    aria-label={`${isOpen ? 'Hide' : 'Show'} what is in ${node.name}`}
                                    onClick={() => toggle(key)}
                                >
                                    <ChevronRight
                                        className={cn(
                                            'size-4 transition-transform',
                                            isOpen && 'rotate-90',
                                        )}
                                    />
                                </Button>
                                <span
                                    aria-hidden
                                    className="flex size-10 shrink-0 items-center justify-center rounded-xl text-base font-semibold text-[var(--accent)]"
                                    style={{
                                        backgroundColor: tint(accent, 14),
                                    }}
                                >
                                    {node.name.trim().charAt(0).toUpperCase()}
                                </span>
                                <div className="min-w-0 flex-1 space-y-2.5">
                                    <div>
                                        <button
                                            type="button"
                                            onClick={() =>
                                                onFocus(node.kind, node.id)
                                            }
                                            className="text-left text-base font-semibold break-words underline-offset-4 hover:text-brand-text hover:underline"
                                            title={`Show the report for ${node.name}`}
                                        >
                                            {node.name}
                                        </button>
                                        <p className="text-sm text-muted-foreground">
                                            {projects > 0 &&
                                                `${plural(projects, 'project')} · `}
                                            {plural(node.items_count, 'item')}
                                        </p>
                                    </div>
                                    {madeOf(node.categories, node.total_cost)}
                                </div>
                            </div>
                            {figures(node.total_cost, true, total, 'all')}
                        </div>

                        {isOpen &&
                            (node.children.length > 0 ||
                                node.items.length > 0) && (
                                <div className="space-y-2 border-t bg-muted/20 p-3 sm:pl-14">
                                    {node.children.map((child) =>
                                        renderProject(child, node),
                                    )}
                                    {node.items.length > 0 && (
                                        <div className="overflow-hidden rounded-lg border bg-background/60">
                                            {renderItems(node)}
                                        </div>
                                    )}
                                </div>
                            )}
                    </section>
                );
            })}

            <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border bg-secondary/60 px-5 py-3">
                <p className="font-semibold">
                    Total{' '}
                    <span className="text-sm font-normal text-muted-foreground">
                        ·{' '}
                        {plural(
                            nodes.length,
                            nodes[0]?.kind === 'project'
                                ? 'project'
                                : 'workspace',
                        )}
                        , {plural(items, 'item')}
                    </span>
                </p>
                <p className="text-lg font-semibold tabular-nums">
                    {money(total)}
                </p>
            </div>
        </div>
    );
}
