import { useMoney } from '@/hooks/use-money';
import { useCan } from '@/lib/auth';
import { TONES } from '@/lib/tones';
import { cn } from '@/lib/utils';
import type { Cost, ItemDetail } from '@/types';

type Part = { label: string; amount: number; color: string };

/**
 * How an item's price is made up, readable at a glance: the selling price
 * (or the cost, without the profit permission) on top, a bar showing what
 * it is made of, then one piece and all pieces as two blocks that sit side
 * by side when there is room and stack when there isn't.
 */
export default function CostSummaryPanel({ item }: { item: ItemDetail }) {
    const money = useMoney();
    const can = useCan();
    const showProfit = can('profit');
    const piece = item.cost;

    // What one piece's price is made of.
    const parts: Part[] = [
        {
            label: 'Materials',
            amount: piece.material_cost,
            color: TONES.materials,
        },
        {
            label: 'Other costs',
            amount: piece.other_cost,
            color: TONES.costs,
        },
        ...(showProfit
            ? [
                  {
                      label: 'Profit',
                      amount: piece.profit,
                      color: 'var(--positive)',
                  },
              ]
            : []),
    ];
    const whole = showProfit ? piece.selling_price : piece.total_cost;

    return (
        <div className="@container space-y-4">
            <div className="space-y-3 rounded-lg border bg-card p-3.5">
                <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                    <p className="text-sm text-muted-foreground">
                        {showProfit ? 'Selling price' : 'Cost'}{' '}
                        <span className="text-xs">each</span>
                    </p>
                    <p className="text-2xl font-semibold tracking-tight tabular-nums">
                        {money(whole)}
                    </p>
                </div>
                {showProfit && (
                    <p className="text-sm text-muted-foreground">
                        Costs {money(piece.total_cost)}, so you make{' '}
                        <span className="font-semibold text-positive">
                            {money(piece.profit)}
                        </span>{' '}
                        a piece ({item.profit_margin}% on top of cost
                        {item.pricing === 'fixed' && ', at a fixed price'}).
                    </p>
                )}

                <div
                    className="flex h-3 w-full overflow-hidden rounded-full bg-muted"
                    role="img"
                    aria-label={parts
                        .map((p) => `${p.label} ${money(p.amount)}`)
                        .join(', ')}
                >
                    {parts.map((part) => (
                        <span
                            key={part.label}
                            className="h-full border-r-2 border-card last:border-r-0"
                            style={{
                                width: `${whole > 0 ? (part.amount / whole) * 100 : 0}%`,
                                backgroundColor: part.color,
                            }}
                        />
                    ))}
                </div>
                <ul className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
                    {parts.map((part) => (
                        <li
                            key={part.label}
                            className="flex items-center gap-1.5"
                        >
                            <span
                                aria-hidden
                                className="size-2.5 rounded-full"
                                style={{ backgroundColor: part.color }}
                            />
                            <span className="text-muted-foreground">
                                {part.label}
                            </span>
                            <span className="font-medium tabular-nums">
                                {money(part.amount)}
                            </span>
                        </li>
                    ))}
                </ul>
            </div>

            <div className="grid gap-3 @lg:grid-cols-2">
                <Breakdown
                    title="One piece"
                    cost={item.cost}
                    showProfit={showProfit}
                />
                <Breakdown
                    title={`All ${item.quantity} pieces`}
                    cost={item.all_pieces}
                    showProfit={showProfit}
                    sellingLabel="Selling value"
                />
            </div>
        </div>
    );
}

/** One piece's or all pieces' figures, one per line, labels left, money right. */
function Breakdown({
    title,
    cost,
    showProfit,
    sellingLabel = 'Selling price',
}: {
    title: string;
    cost: Cost;
    showProfit: boolean;
    sellingLabel?: string;
}) {
    const money = useMoney();
    const rows: {
        label: string;
        amount: number;
        className?: string;
        color?: string;
    }[] = [
        {
            label: 'Materials',
            amount: cost.material_cost,
            color: TONES.materials,
        },
        { label: 'Other costs', amount: cost.other_cost, color: TONES.costs },
        {
            label: 'Total cost',
            amount: cost.total_cost,
            className: 'border-t pt-2 font-semibold',
        },
        ...(showProfit
            ? [
                  {
                      label: 'Profit',
                      amount: cost.profit,
                      className: 'text-positive',
                      color: 'var(--positive)',
                  },
                  {
                      label: sellingLabel,
                      amount: cost.selling_price,
                      className: 'border-t pt-2 font-semibold',
                  },
              ]
            : []),
    ];

    return (
        <div className="rounded-lg border bg-card p-3.5">
            <p className="mb-2 text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                {title}
            </p>
            <dl className="space-y-1.5 text-sm">
                {rows.map((row) => (
                    <div
                        key={row.label}
                        className={cn(
                            'flex items-center justify-between gap-3',
                            row.className,
                        )}
                    >
                        <dt className="flex min-w-0 items-center gap-2">
                            {row.color && (
                                <span
                                    aria-hidden
                                    className="size-2 shrink-0 rounded-full"
                                    style={{ backgroundColor: row.color }}
                                />
                            )}
                            <span className="truncate">{row.label}</span>
                        </dt>
                        <dd className="shrink-0 text-right whitespace-nowrap tabular-nums">
                            {money(row.amount)}
                        </dd>
                    </div>
                ))}
            </dl>
        </div>
    );
}
