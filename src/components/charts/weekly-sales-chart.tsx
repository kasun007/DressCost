import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from 'recharts';
import { ChartContainer, ChartTooltip } from '@/components/ui/chart';
import type { ChartConfig } from '@/components/ui/chart';

export type WeekPoint = {
    /** The Monday it starts, "YYYY-MM-DD". */
    week: string;
    /** "30 Nov – 6 Dec 2026", for the tooltip. */
    label: string;
    /** "30 Nov", for the axis. */
    short: string;
    pieces: number;
};

type Props = {
    weeks: WeekPoint[];
    /** What the bars count, e.g. "Pieces sold" or an item's name. */
    name: string;
    /** Called with a week's Monday when its column is clicked. */
    onSelect?: (week: string) => void;
};

function WeekTooltip({
    active,
    payload,
}: {
    active?: boolean;
    payload?: { payload: WeekPoint }[];
}) {
    const point = payload?.[0]?.payload;
    if (!active || !point) {
        return null;
    }

    return (
        <div className="rounded-lg border bg-background px-3 py-2 text-xs shadow-lift">
            <p className="font-medium">{point.label}</p>
            <p className="text-muted-foreground tabular-nums">
                {point.pieces} {point.pieces === 1 ? 'piece' : 'pieces'} sold
            </p>
        </div>
    );
}

/**
 * Pieces sold each week (Monday to Sunday) as columns, one colour. Weeks
 * with no sales stay in place as gaps, so the selling pattern shows.
 */
export default function WeeklySalesChart({ weeks, name, onSelect }: Props) {
    const config: ChartConfig = {
        pieces: { label: name, color: 'var(--chart-1)' },
    };

    return (
        <ChartContainer config={config} className="h-72 w-full">
            <BarChart
                data={weeks}
                margin={{ top: 8, right: 8, left: 0, bottom: 0 }}
                barCategoryGap="18%"
            >
                <CartesianGrid vertical={false} strokeDasharray="3 3" />
                <XAxis
                    dataKey="short"
                    tickLine={false}
                    axisLine={false}
                    tick={{ fontSize: 12 }}
                    interval="preserveStartEnd"
                    minTickGap={16}
                />
                <YAxis
                    allowDecimals={false}
                    tickLine={false}
                    axisLine={false}
                    width={40}
                />
                <ChartTooltip
                    cursor={{ fill: 'var(--muted)', opacity: 0.6 }}
                    content={<WeekTooltip />}
                />
                <Bar
                    dataKey="pieces"
                    fill="var(--color-pieces)"
                    radius={[4, 4, 0, 0]}
                    maxBarSize={40}
                    className={onSelect ? 'cursor-pointer' : undefined}
                    onClick={(_, index) => onSelect?.(weeks[index].week)}
                />
            </BarChart>
        </ChartContainer>
    );
}
