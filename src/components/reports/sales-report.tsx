import { useState } from 'react';
import WeeklySalesChart from '@/components/charts/weekly-sales-chart';
import Section, { percent, ShareBar, Stat } from '@/components/reports/section';
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from '@/components/ui/select';
import {
    Table,
    TableBody,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { useMoney } from '@/hooks/use-money';
import { useCan } from '@/lib/auth';
import { formatDate } from '@/lib/dates';
import { Link } from '@/lib/router';
import { cn } from '@/lib/utils';
import { show as showProject } from '@/routes/projects';
import type { SalesItem, SalesReport as Sales } from '@/types';

const ALL = 'all';

/** How many weeks the week-by-week table lists before "Show all". */
const RECENT_WEEKS = 12;

type Props = {
    sales: Sales;
    /** Limit the report to one week, from its Monday. */
    onSelectWeek: (week: string) => void;
};

const plural = (count: number, word: string) =>
    `${count} ${word}${count === 1 ? '' : 's'}`;

/**
 * Pieces sold week by week (Monday to Sunday): the overall pattern or one
 * item's, each item's pattern as a strip of small bars, sizes, and the
 * weeks themselves.
 */
export default function SalesReport({ sales, onSelectWeek }: Props) {
    const money = useMoney();
    const can = useCan();
    const [itemId, setItemId] = useState(ALL);
    const [allWeeks, setAllWeeks] = useState(false);
    const { summary, weeks, items } = sales;

    if (summary.pieces === 0) {
        return (
            <p className="rounded-xl border border-dashed bg-card p-8 text-center text-sm text-muted-foreground">
                No sales recorded for these filters. To record one, open a
                project, open an item and choose Record sale.
            </p>
        );
    }

    const sold = items.filter((item) => item.sold > 0);
    const chosen = sold.find((item) => String(item.id) === itemId);
    const points = weeks.map((week, index) => ({
        week: week.week,
        label: week.label,
        short: week.short,
        pieces: chosen ? chosen.weekly[index] : week.pieces,
    }));
    const peak = Math.max(1, ...items.flatMap((item) => item.weekly));
    const listedWeeks = allWeeks
        ? [...weeks].reverse()
        : [...weeks].reverse().slice(0, RECENT_WEEKS);

    return (
        <div className="space-y-8">
            <div
                className={cn(
                    'grid gap-3 sm:grid-cols-2',
                    can('profit') ? 'xl:grid-cols-5' : 'xl:grid-cols-4',
                )}
            >
                <Stat
                    label="Pieces sold"
                    value={String(summary.pieces)}
                    detail={`${plural(summary.sales_count, 'sale')} of ${plural(summary.items_sold, 'item')}`}
                />
                <Stat
                    label="A week, on average"
                    value={String(summary.average_per_week)}
                    detail={`Over ${plural(summary.weeks, 'week')}`}
                />
                <Stat
                    label="Best week"
                    value={
                        summary.best_week
                            ? String(summary.best_week.pieces)
                            : '—'
                    }
                    detail={summary.best_week?.label}
                />
                <Stat
                    label="Best seller"
                    value={summary.best_item?.name ?? '—'}
                    detail={
                        summary.best_item
                            ? plural(summary.best_item.pieces, 'piece')
                            : undefined
                    }
                />
                {can('profit') && summary.sales_value !== undefined && (
                    <Stat
                        label="Sales value"
                        value={money(summary.sales_value)}
                        detail="At each item's selling price"
                    />
                )}
            </div>

            <Section
                title="Pieces sold each week"
                description="Weeks run Monday to Sunday; weeks with no sales show as gaps. Click a week to see only that week."
                action={
                    <Select value={itemId} onValueChange={setItemId}>
                        <SelectTrigger
                            className="w-full sm:w-64"
                            aria-label="Show the pattern of"
                        >
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectItem value={ALL}>All items</SelectItem>
                            {sold.map((item) => (
                                <SelectItem
                                    key={item.id}
                                    value={String(item.id)}
                                >
                                    {item.name}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                }
            >
                <div className="rounded-xl border bg-card p-4">
                    <WeeklySalesChart
                        weeks={points}
                        name={chosen?.name ?? 'Pieces sold'}
                        onSelect={onSelectWeek}
                    />
                </div>
            </Section>

            <Section
                title="Sales by item"
                description="Each item's weekly pattern, what is sold and what is left. Left counts every sale, whatever the dates chosen."
            >
                <div className="overflow-x-auto rounded-xl border bg-card">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead className="pl-4">Item</TableHead>
                                <TableHead>Week by week</TableHead>
                                <TableHead className="text-right">
                                    Sold
                                </TableHead>
                                <TableHead className="text-right">
                                    A week
                                </TableHead>
                                <TableHead className="text-right">
                                    Made
                                </TableHead>
                                <TableHead className="text-right">
                                    Left
                                </TableHead>
                                <TableHead className="w-32">Sold %</TableHead>
                                <TableHead>Last sold</TableHead>
                                {can('profit') && (
                                    <TableHead className="pr-4 text-right">
                                        Sales value
                                    </TableHead>
                                )}
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {items.map((item) => (
                                <TableRow key={item.id}>
                                    <TableCell className="pl-4">
                                        <p className="font-medium">
                                            {item.name}
                                        </p>
                                        <Link
                                            href={showProject(item.project_id)}
                                            className="text-xs text-muted-foreground hover:underline"
                                        >
                                            {item.project_name}
                                        </Link>
                                    </TableCell>
                                    <TableCell>
                                        <Pattern item={item} peak={peak} />
                                    </TableCell>
                                    <TableCell className="text-right font-semibold tabular-nums">
                                        {item.sold}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {item.per_week}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {item.made}
                                    </TableCell>
                                    <TableCell
                                        className={cn(
                                            'text-right tabular-nums',
                                            item.left < 0 && 'text-warning',
                                        )}
                                    >
                                        {item.left}
                                    </TableCell>
                                    <TableCell>
                                        <div className="flex items-center gap-2">
                                            <ShareBar
                                                share={item.sell_through ?? 0}
                                            />
                                            <span className="w-12 text-right text-xs tabular-nums">
                                                {percent(item.sell_through)}
                                            </span>
                                        </div>
                                    </TableCell>
                                    <TableCell className="text-sm whitespace-nowrap text-muted-foreground">
                                        {item.last_sold_on
                                            ? formatDate(item.last_sold_on)
                                            : 'Not sold'}
                                    </TableCell>
                                    {can('profit') && (
                                        <TableCell className="pr-4 text-right tabular-nums">
                                            {money(item.sales_value ?? 0)}
                                        </TableCell>
                                    )}
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            </Section>

            <div className="grid gap-8 lg:grid-cols-2">
                <Section
                    title="Sold by size"
                    description="Which sizes sell, as a share of the pieces sold."
                >
                    <div className="space-y-3 rounded-xl border bg-card p-4">
                        {sales.sizes.map((size) => (
                            <div key={size.key} className="space-y-1">
                                <div className="flex justify-between text-sm">
                                    <span>{size.label}</span>
                                    <span className="tabular-nums">
                                        {size.pieces}{' '}
                                        <span className="text-muted-foreground">
                                            ({percent(size.share)})
                                        </span>
                                    </span>
                                </div>
                                <ShareBar share={size.share ?? 0} />
                            </div>
                        ))}
                    </div>
                </Section>

                <Section
                    title="Week by week"
                    description="Latest week first, with the change from the week before."
                >
                    <div className="overflow-x-auto rounded-xl border bg-card">
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead className="pl-4">Week</TableHead>
                                    <TableHead className="text-right">
                                        Pieces
                                    </TableHead>
                                    <TableHead
                                        className={cn(
                                            'text-right',
                                            !can('profit') && 'pr-4',
                                        )}
                                    >
                                        Change
                                    </TableHead>
                                    {can('profit') && (
                                        <TableHead className="pr-4 text-right">
                                            Sales value
                                        </TableHead>
                                    )}
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {listedWeeks.map((week) => (
                                    <TableRow key={week.week}>
                                        <TableCell className="pl-4 whitespace-nowrap">
                                            <button
                                                type="button"
                                                onClick={() =>
                                                    onSelectWeek(week.week)
                                                }
                                                className="hover:underline"
                                            >
                                                {week.label}
                                            </button>
                                        </TableCell>
                                        <TableCell className="text-right font-medium tabular-nums">
                                            {week.pieces}
                                        </TableCell>
                                        <TableCell
                                            className={cn(
                                                'text-right text-muted-foreground tabular-nums',
                                                !can('profit') && 'pr-4',
                                            )}
                                        >
                                            {week.change === null
                                                ? '—'
                                                : week.change > 0
                                                  ? `+${week.change}`
                                                  : week.change}
                                        </TableCell>
                                        {can('profit') && (
                                            <TableCell className="pr-4 text-right tabular-nums">
                                                {money(week.sales_value ?? 0)}
                                            </TableCell>
                                        )}
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                        {weeks.length > RECENT_WEEKS && (
                            <div className="border-t p-1 text-center">
                                <button
                                    type="button"
                                    onClick={() => setAllWeeks(!allWeeks)}
                                    className="rounded-md px-3 py-1.5 text-sm text-muted-foreground hover:bg-muted hover:text-foreground"
                                >
                                    {allWeeks
                                        ? `Show the last ${RECENT_WEEKS} weeks`
                                        : `Show all ${weeks.length} weeks`}
                                </button>
                            </div>
                        )}
                    </div>
                </Section>
            </div>
        </div>
    );
}

/** An item's weeks as a strip of small bars, scaled to the busiest week. */
function Pattern({ item, peak }: { item: SalesItem; peak: number }) {
    // The latest 26 weeks fit in the column.
    const recent = item.weekly.slice(-26);

    return (
        <div
            className="flex h-6 items-end gap-px"
            role="img"
            aria-label={`${item.name}: ${recent.join(', ')} pieces in the last ${recent.length} weeks`}
        >
            {recent.map((pieces, index) => (
                <span
                    key={index}
                    className={cn(
                        'w-1.5 rounded-t-sm',
                        pieces > 0 ? 'bg-[var(--chart-1)]' : 'bg-muted',
                    )}
                    style={{
                        height:
                            pieces > 0
                                ? `${Math.max(15, (pieces / peak) * 100)}%`
                                : '2px',
                    }}
                />
            ))}
        </div>
    );
}
