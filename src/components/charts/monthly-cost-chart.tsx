import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from 'recharts';
import MoneyTooltip from '@/components/charts/money-tooltip';
import {
    ChartContainer,
    ChartLegend,
    ChartLegendContent,
    ChartTooltip,
} from '@/components/ui/chart';
import { useMoney } from '@/hooks/use-money';
import { buildSeries } from '@/lib/chart-series';
import type { MonthTotal } from '@/types';

type Props = {
    months: MonthTotal[];
    /** Every costing type in fixed order, so colours follow each type. */
    categories: string[];
    /** Called with a month ("2026-03") when its column is clicked. */
    onSelect?: (month: string) => void;
};

/**
 * Stacked monthly columns split by costing type, so both the total and the
 * mix of costs can be followed over time.
 */
export default function MonthlyCostChart({
    months,
    categories,
    onSelect,
}: Props) {
    const compactMoney = useMoney({ compact: true });
    const { series, keyOf, config } = buildSeries(categories);

    const data = months.map((month) => {
        const row: Record<string, number | string> = {
            month: month.month,
            label: month.label,
        };

        series.forEach((s) => (row[s.key] = 0));
        month.categories.forEach(({ name, amount }) => {
            const key = keyOf(name);
            row[key] = Number(row[key] ?? 0) + amount;
        });

        return row;
    });

    const visible = series.filter((s) =>
        data.some((row) => Number(row[s.key]) > 0),
    );

    return (
        <ChartContainer config={config} className="h-80 w-full">
            <BarChart
                data={data}
                margin={{ top: 8, right: 8, left: 4, bottom: 0 }}
                barCategoryGap="20%"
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
                    cursor={{ fill: 'var(--muted)', opacity: 0.6 }}
                    content={<MoneyTooltip series={visible} />}
                />
                <ChartLegend content={<ChartLegendContent />} />
                {visible.map((s) => (
                    <Bar
                        key={s.key}
                        dataKey={s.key}
                        name={s.key}
                        stackId="costs"
                        fill={s.color}
                        stroke="var(--card)"
                        strokeWidth={2}
                        maxBarSize={48}
                        className={onSelect ? 'cursor-pointer' : undefined}
                        onClick={(_, index) =>
                            onSelect?.(String(data[index].month))
                        }
                    />
                ))}
            </BarChart>
        </ChartContainer>
    );
}
