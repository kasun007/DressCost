import { TriangleAlert } from 'lucide-react';
import Section, {
    Note,
    percent,
    ShareBar,
    Stat,
} from '@/components/reports/section';
import {
    Table,
    TableBody,
    TableCell,
    TableFooter,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { useMoney } from '@/hooks/use-money';
import { Link } from '@/lib/router';
import { show as showProject } from '@/routes/projects';
import type { ProfitReport as Profit, ReportLevel } from '@/types';

type Props = {
    profit: Profit;
    /** "workspaces", "the projects in 2026 Fashion"… */
    splitLabel: string;
    costTypeFiltered: boolean;
    onFocus: (kind: ReportLevel, id: number) => void;
};

/**
 * Expected profit and margins: totals, profit by workspace, project or item,
 * the least profitable items and how margins are spread.
 */
export default function ProfitReport({
    profit,
    splitLabel,
    costTypeFiltered,
    onFocus,
}: Props) {
    const money = useMoney();
    const { total } = profit;
    const totalItems = profit.bands.reduce((sum, b) => sum + b.items_count, 0);

    return (
        <div className="space-y-8">
            {costTypeFiltered && (
                <Note>
                    Profit always counts every costing type, so the costing type
                    filter doesn't apply here.
                </Note>
            )}

            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                <Stat
                    label="Total cost"
                    value={money(total.total_cost)}
                    detail={`${total.items_count} items · ${total.pieces} pieces`}
                />
                <Stat
                    label="Selling value"
                    value={money(total.selling_price)}
                    detail="If every piece sells at its price"
                />
                <Stat
                    label="Expected profit"
                    value={money(total.profit)}
                    tone={total.profit < 0 ? 'negative' : 'positive'}
                />
                <Stat
                    label="Average margin"
                    value={percent(total.margin)}
                    detail="Profit as a share of cost"
                />
            </div>

            <Section
                title="Profit by row"
                description={`Cost, selling value and profit for ${splitLabel}. Click a name to focus on it.`}
            >
                <div className="overflow-x-auto rounded-xl border bg-card">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead className="pl-4">Name</TableHead>
                                <TableHead className="text-right">
                                    Pieces
                                </TableHead>
                                <TableHead className="text-right">
                                    Total cost
                                </TableHead>
                                <TableHead className="text-right">
                                    Selling value
                                </TableHead>
                                <TableHead className="text-right">
                                    Profit
                                </TableHead>
                                <TableHead className="w-40 pr-4 text-right">
                                    Margin
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {profit.rows.map((row) => (
                                <TableRow key={`${row.kind}-${row.id}`}>
                                    <TableCell className="pl-4 font-medium">
                                        {row.kind === 'item' ? (
                                            row.name
                                        ) : (
                                            <button
                                                type="button"
                                                onClick={() =>
                                                    onFocus(
                                                        row.kind as ReportLevel,
                                                        row.id,
                                                    )
                                                }
                                                className="text-left text-primary underline-offset-4 hover:underline"
                                            >
                                                {row.name}
                                            </button>
                                        )}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {row.pieces}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {money(row.total_cost)}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {money(row.selling_price)}
                                    </TableCell>
                                    <TableCell className="text-right text-positive tabular-nums">
                                        {money(row.profit)}
                                    </TableCell>
                                    <TableCell className="pr-4">
                                        <div className="flex items-center justify-end gap-2">
                                            <ShareBar
                                                share={Math.min(
                                                    100,
                                                    row.margin ?? 0,
                                                )}
                                                color="var(--positive)"
                                            />
                                            <span className="w-12 text-right tabular-nums">
                                                {percent(row.margin)}
                                            </span>
                                        </div>
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableCell className="pl-4">Total</TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {total.pieces}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {money(total.total_cost)}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {money(total.selling_price)}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {money(total.profit)}
                                </TableCell>
                                <TableCell className="pr-4 text-right tabular-nums">
                                    {percent(total.margin)}
                                </TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </div>
            </Section>

            <div className="grid gap-8 xl:grid-cols-[1fr_24rem]">
                <Section
                    title="Least profitable items"
                    description="The five items with the lowest margin. Check their prices."
                >
                    <div className="overflow-x-auto rounded-xl border bg-card">
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead className="pl-4">Item</TableHead>
                                    <TableHead className="text-right">
                                        Margin
                                    </TableHead>
                                    <TableHead className="text-right">
                                        Profit per piece
                                    </TableHead>
                                    <TableHead className="pr-4 text-right">
                                        Profit
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {profit.least_profitable.map((item) => (
                                    <TableRow key={item.id}>
                                        <TableCell className="pl-4">
                                            <Link
                                                href={showProject(
                                                    item.project_id,
                                                )}
                                                className="font-medium text-primary underline-offset-4 hover:underline"
                                            >
                                                {item.name}
                                            </Link>
                                            <p className="text-xs text-muted-foreground">
                                                {item.project_name} ·{' '}
                                                {item.pieces} pieces
                                            </p>
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {item.margin < 15 ? (
                                                <span className="inline-flex items-center gap-1 font-medium text-warning">
                                                    <TriangleAlert
                                                        className="size-3.5"
                                                        aria-label="Low margin"
                                                    />
                                                    {percent(item.margin)}
                                                </span>
                                            ) : (
                                                percent(item.margin)
                                            )}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {money(item.profit_per_piece)}
                                        </TableCell>
                                        <TableCell className="pr-4 text-right tabular-nums">
                                            {money(item.profit)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </Section>

                <Section
                    title="Margin spread"
                    description="How many items are priced at each margin."
                >
                    <ul className="space-y-4 rounded-xl border bg-card p-4">
                        {profit.bands.map((band) => {
                            const share =
                                totalItems > 0
                                    ? (band.items_count / totalItems) * 100
                                    : 0;

                            return (
                                <li key={band.key} className="space-y-1.5">
                                    <div className="flex items-baseline gap-2 text-sm">
                                        <span className="flex flex-1 items-center gap-1.5 font-medium">
                                            {band.key === 'low' &&
                                                band.items_count > 0 && (
                                                    <TriangleAlert
                                                        className="size-3.5 text-warning"
                                                        aria-label="Low margin"
                                                    />
                                                )}
                                            {band.label}
                                        </span>
                                        <span className="tabular-nums">
                                            {band.items_count} item
                                            {band.items_count === 1 ? '' : 's'}
                                        </span>
                                        <span className="w-10 text-right text-xs text-muted-foreground tabular-nums">
                                            {Math.round(share)}%
                                        </span>
                                    </div>
                                    <ShareBar share={share} />
                                    <p className="text-xs text-muted-foreground">
                                        {band.pieces} pieces · cost{' '}
                                        {money(band.total_cost)} · profit{' '}
                                        {money(band.profit)}
                                    </p>
                                </li>
                            );
                        })}
                    </ul>
                </Section>
            </div>
        </div>
    );
}
