import { CartesianGrid, Line, LineChart, XAxis, YAxis } from 'recharts';
import { ChartContainer, ChartTooltip } from '@/components/ui/chart';
import { useMoney } from '@/hooks/use-money';
import type { MonthTotal } from '@/types';

const config = {
    cost_per_piece: { label: 'Cost per piece', color: 'var(--chart-1)' },
};

/**
 * The average cost of one piece, month by month. Months without items leave
 * a gap rather than dropping to zero.
 */
export default function CostPerPieceChart({
    months,
}: {
    months: MonthTotal[];
}) {
    const money = useMoney();
    const compactMoney = useMoney({ compact: true });

    const data = months.map((month) => ({
        label: month.label,
        cost_per_piece: month.cost_per_piece,
        pieces: month.pieces,
    }));

    return (
        <ChartContainer config={config} className="h-64 w-full">
            <LineChart
                data={data}
                margin={{ top: 8, right: 12, left: 4, bottom: 0 }}
            >
                <CartesianGrid vertical={false} strokeDasharray="3 3" />
                <XAxis
                    dataKey="label"
                    tickLine={false}
                    axisLine={false}
                    tick={{ fontSize: 12 }}
                    interval="preserveStartEnd"
                    minTickGap={12}
                />
                <YAxis
                    tickFormatter={compactMoney}
                    tickLine={false}
                    axisLine={false}
                    width={72}
                />
                <ChartTooltip
                    cursor={{
                        stroke: 'var(--muted-foreground)',
                        strokeWidth: 1,
                    }}
                    content={({ active, payload, label }) => {
                        const row = payload?.[0]?.payload as
                            (typeof data)[number] | undefined;

                        if (!active || !row) {
                            return null;
                        }

                        return (
                            <div className="grid gap-1 rounded-lg border bg-popover px-3 py-2 text-xs shadow-lg">
                                <p className="font-semibold">{label}</p>
                                <p className="text-muted-foreground">
                                    {row.cost_per_piece === null
                                        ? 'No items'
                                        : `${money(row.cost_per_piece)} per piece · ${row.pieces} pieces`}
                                </p>
                            </div>
                        );
                    }}
                />
                <Line
                    dataKey="cost_per_piece"
                    type="monotone"
                    stroke="var(--color-cost_per_piece)"
                    strokeWidth={2}
                    dot={{ r: 4, strokeWidth: 2, fill: 'var(--card)' }}
                    activeDot={{ r: 5, strokeWidth: 2, stroke: 'var(--card)' }}
                    connectNulls={false}
                />
            </LineChart>
        </ChartContainer>
    );
}
