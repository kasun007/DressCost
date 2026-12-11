import { useState } from 'react';
import Section, { percent, ShareBar } from '@/components/reports/section';
import {
    Table,
    TableBody,
    TableCell,
    TableFooter,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { useMoney } from '@/hooks/use-money';
import { toLabel } from '@/lib/labels';
import { Link } from '@/lib/router';
import { show as showProject } from '@/routes/projects';
import type { ItemRef, ProductionReport as Production, SizeRow } from '@/types';

type Props = {
    production: Production;
    splitLabel: string;
};

/**
 * Production: pieces by size, cost per piece by item type, and the biggest
 * items by cost or by pieces.
 */
export default function ProductionReport({ production, splitLabel }: Props) {
    const money = useMoney();
    const [biggestBy, setBiggestBy] = useState<'cost' | 'pieces'>('cost');
    const biggest =
        biggestBy === 'cost'
            ? production.biggest_by_cost
            : production.biggest_by_pieces;

    return (
        <div className="space-y-8">
            <Section
                title="Pieces by size"
                description="How many pieces are made in each size, to plan fabric and patterns."
            >
                <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                    {production.sizes.map((size) => (
                        <div
                            key={size.key}
                            className="space-y-2 rounded-xl border bg-card p-4 shadow-soft"
                        >
                            <div className="flex items-baseline justify-between">
                                <p className="text-sm text-muted-foreground">
                                    {size.label}
                                </p>
                                <p className="text-xs text-muted-foreground tabular-nums">
                                    {percent(size.share)}
                                </p>
                            </div>
                            <p className="text-2xl font-semibold tabular-nums">
                                {size.pieces}
                                <span className="ml-1 text-sm font-normal text-muted-foreground">
                                    pieces
                                </span>
                            </p>
                            <ShareBar share={size.share} />
                        </div>
                    ))}
                </div>
                <div className="grid gap-6 xl:grid-cols-2">
                    <SizeTable
                        title={`By ${splitLabel.replace(/^the /, '')}`}
                        rows={production.sizes_by_unit}
                    />
                    <SizeTable
                        title="By item type"
                        rows={production.sizes_by_type}
                    />
                </div>
            </Section>

            <Section
                title="Cost per piece by item type"
                description="The average, lowest and highest cost of one piece of each type. Useful when quoting new work."
            >
                <div className="overflow-x-auto rounded-xl border bg-card">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead className="pl-4">Type</TableHead>
                                <TableHead className="text-right">
                                    Items
                                </TableHead>
                                <TableHead className="text-right">
                                    Pieces
                                </TableHead>
                                <TableHead className="text-right">
                                    Average per piece
                                </TableHead>
                                <TableHead>Lowest</TableHead>
                                <TableHead className="pr-4">Highest</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {production.cost_by_type.map((type) => (
                                <TableRow key={type.type}>
                                    <TableCell className="pl-4 font-medium">
                                        {type.label}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {type.items_count}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {type.pieces}
                                    </TableCell>
                                    <TableCell className="text-right font-semibold tabular-nums">
                                        {money(type.average)}
                                    </TableCell>
                                    <TableCell>
                                        <ItemAmount item={type.lowest} />
                                    </TableCell>
                                    <TableCell className="pr-4">
                                        <ItemAmount item={type.highest} />
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            </Section>

            <Section
                title="Biggest items"
                description="The ten items that cost the most, or that make the most pieces."
                action={
                    <ToggleGroup
                        type="single"
                        variant="outline"
                        size="sm"
                        value={biggestBy}
                        onValueChange={(value) =>
                            value && setBiggestBy(value as 'cost' | 'pieces')
                        }
                    >
                        <ToggleGroupItem value="cost" className="px-3">
                            By total cost
                        </ToggleGroupItem>
                        <ToggleGroupItem value="pieces" className="px-3">
                            By pieces
                        </ToggleGroupItem>
                    </ToggleGroup>
                }
            >
                <div className="overflow-x-auto rounded-xl border bg-card">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead className="w-10 pl-4">#</TableHead>
                                <TableHead>Item</TableHead>
                                <TableHead>Type</TableHead>
                                <TableHead className="text-right">
                                    Pieces
                                </TableHead>
                                <TableHead className="text-right">
                                    Cost per piece
                                </TableHead>
                                <TableHead className="pr-4 text-right">
                                    Total cost
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {biggest.map((item, index) => (
                                <TableRow key={item.id}>
                                    <TableCell className="pl-4 text-muted-foreground tabular-nums">
                                        {index + 1}
                                    </TableCell>
                                    <TableCell>
                                        <Link
                                            href={showProject(item.project_id)}
                                            className="font-medium text-primary underline-offset-4 hover:underline"
                                        >
                                            {item.name}
                                        </Link>
                                        <p className="text-xs text-muted-foreground">
                                            {item.project_name}
                                        </p>
                                    </TableCell>
                                    <TableCell>{toLabel(item.type)}</TableCell>
                                    <TableCell
                                        className={
                                            'text-right tabular-nums ' +
                                            (biggestBy === 'pieces'
                                                ? 'font-semibold'
                                                : '')
                                        }
                                    >
                                        {item.pieces}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {money(item.cost_per_piece)}
                                    </TableCell>
                                    <TableCell
                                        className={
                                            'pr-4 text-right tabular-nums ' +
                                            (biggestBy === 'cost'
                                                ? 'font-semibold'
                                                : '')
                                        }
                                    >
                                        {money(item.total_cost)}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            </Section>
        </div>
    );
}

function ItemAmount({ item }: { item: ItemRef }) {
    const money = useMoney();

    return (
        <div>
            <p className="tabular-nums">{money(item.amount)}</p>
            <Link
                href={showProject(item.project_id)}
                className="text-xs text-muted-foreground underline-offset-4 hover:underline"
            >
                {item.name}
            </Link>
        </div>
    );
}

function SizeTable({ title, rows }: { title: string; rows: SizeRow[] }) {
    const totals = [0, 1, 2, 3].map((i) =>
        rows.reduce((sum, row) => sum + row.quantities[i], 0),
    );
    const all = totals.reduce((sum, n) => sum + n, 0);

    return (
        <div className="overflow-x-auto rounded-xl border bg-card">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead className="pl-4">{toLabel(title)}</TableHead>
                        <TableHead className="text-right">Small</TableHead>
                        <TableHead className="text-right">Medium</TableHead>
                        <TableHead className="text-right">Large</TableHead>
                        <TableHead className="text-right">XL</TableHead>
                        <TableHead className="pr-4 text-right">
                            Pieces
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {rows.map((row) => (
                        <TableRow key={`${row.kind}-${row.id ?? row.name}`}>
                            <TableCell className="max-w-56 truncate pl-4 font-medium">
                                {row.name}
                            </TableCell>
                            {row.quantities.map((q, i) => (
                                <TableCell
                                    key={i}
                                    className={
                                        'text-right tabular-nums ' +
                                        (q === 0 ? 'text-muted-foreground' : '')
                                    }
                                >
                                    {q}
                                </TableCell>
                            ))}
                            <TableCell className="pr-4 text-right font-medium tabular-nums">
                                {row.pieces}
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
                <TableFooter>
                    <TableRow>
                        <TableCell className="pl-4">Total</TableCell>
                        {totals.map((n, i) => (
                            <TableCell
                                key={i}
                                className="text-right tabular-nums"
                            >
                                {n}
                            </TableCell>
                        ))}
                        <TableCell className="pr-4 text-right tabular-nums">
                            {all}
                        </TableCell>
                    </TableRow>
                </TableFooter>
            </Table>
        </div>
    );
}
