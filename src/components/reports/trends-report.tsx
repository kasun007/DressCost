import CostPerPieceChart from '@/components/charts/cost-per-piece-chart';
import MonthlyCostChart from '@/components/charts/monthly-cost-chart';
import CostByYear from '@/components/cost-by-year';
import Section from '@/components/reports/section';
import { Card, CardContent } from '@/components/ui/card';
import {
    Table,
    TableBody,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { useMoney } from '@/hooks/use-money';
import { buildSeries } from '@/lib/chart-series';
import { cn } from '@/lib/utils';
import type { MonthTotal, QuarterTotal, YearTotal } from '@/types';

type Props = {
    months: MonthTotal[];
    quarters: QuarterTotal[];
    years: YearTotal[];
    /** Every costing type in fixed order, so colours follow each type. */
    categories: string[];
    onSelectMonth: (month: string) => void;
    onSelectQuarter: (quarter: string) => void;
    onSelectYear: (year: string) => void;
};

/**
 * Costs over time: by month (split by costing type), the average cost per
 * piece, by quarter and by year. Clicking a period filters the report to it.
 */
export default function TrendsReport({
    months,
    quarters,
    years,
    categories,
    onSelectMonth,
    onSelectQuarter,
    onSelectYear,
}: Props) {
    return (
        <div className="space-y-8">
            <Section
                title="Cost by month"
                description="Each month's costs by costing type, by when items were saved. Click a column to show only that month."
            >
                <Card>
                    <CardContent>
                        <MonthlyCostChart
                            months={months}
                            categories={categories}
                            onSelect={onSelectMonth}
                        />
                    </CardContent>
                </Card>
            </Section>

            <Section
                title="Average cost per piece"
                description="What one piece cost on average, month by month. Gaps are months without items."
            >
                <Card>
                    <CardContent>
                        <CostPerPieceChart months={months} />
                    </CardContent>
                </Card>
            </Section>

            <Section
                title="Cost by quarter"
                description="Each quarter's costs by costing type. Click a quarter to show only it."
            >
                <QuarterTable
                    quarters={quarters}
                    categories={categories}
                    onSelect={onSelectQuarter}
                />
            </Section>

            <Section
                title="Cost by year"
                description="Items, pieces and costs by the year they were saved, with the change from the year before. Click a year to show only it."
            >
                <CostByYear years={years} onSelect={onSelectYear} />
            </Section>
        </div>
    );
}

function QuarterTable({
    quarters,
    categories,
    onSelect,
}: {
    quarters: QuarterTotal[];
    categories: string[];
    onSelect: (quarter: string) => void;
}) {
    const money = useMoney();
    const { series, keyOf } = buildSeries(categories);

    // Only the costing types that appear, in their fixed order.
    const used = categories.filter((name) =>
        quarters.some((q) => q.categories.some((c) => c.name === name)),
    );
    const amountOf = (quarter: QuarterTotal, name: string) =>
        quarter.categories.find((c) => c.name === name)?.amount ?? 0;

    return (
        <div className="overflow-x-auto rounded-xl border bg-card">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead className="pl-4">Quarter</TableHead>
                        <TableHead className="text-right">Items</TableHead>
                        <TableHead className="text-right">
                            Cost per piece
                        </TableHead>
                        <TableHead className="text-right">Total cost</TableHead>
                        {used.map((name) => (
                            <TableHead
                                key={name}
                                className="text-right last:pr-4"
                            >
                                <span className="inline-flex items-center gap-1.5">
                                    <span
                                        className="size-2 rounded-sm"
                                        style={{
                                            backgroundColor: series.find(
                                                (s) => s.key === keyOf(name),
                                            )?.color,
                                        }}
                                        aria-hidden
                                    />
                                    {name}
                                </span>
                            </TableHead>
                        ))}
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {quarters.map((quarter) => (
                        <TableRow key={quarter.quarter}>
                            <TableCell className="pl-4 font-medium">
                                <button
                                    type="button"
                                    onClick={() => onSelect(quarter.quarter)}
                                    className="text-primary underline-offset-4 hover:underline"
                                >
                                    {quarter.label}
                                </button>
                            </TableCell>
                            <TableCell className="text-right tabular-nums">
                                {quarter.items_count}
                            </TableCell>
                            <TableCell className="text-right tabular-nums">
                                {quarter.cost_per_piece === null
                                    ? '—'
                                    : money(quarter.cost_per_piece)}
                            </TableCell>
                            <TableCell className="text-right font-medium tabular-nums">
                                {money(quarter.total_cost)}
                            </TableCell>
                            {used.map((name) => (
                                <TableCell
                                    key={name}
                                    className={cn(
                                        'text-right tabular-nums last:pr-4',
                                        amountOf(quarter, name) === 0 &&
                                            'text-muted-foreground',
                                    )}
                                >
                                    {money(amountOf(quarter, name))}
                                </TableCell>
                            ))}
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
        </div>
    );
}
