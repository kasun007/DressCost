import { Pencil, Plus, ShoppingBag } from 'lucide-react';
import PanelSection from '@/components/panel-section';
import { useState } from 'react';
import ConfirmDeleteButton from '@/components/confirm-delete-button';
import SaleFormDialog from '@/components/sale-form-dialog';
import { Button } from '@/components/ui/button';
import { api } from '@/lib/api';
import { useMoney } from '@/hooks/use-money';
import { useCan } from '@/lib/auth';
import { formatDate } from '@/lib/dates';
import { SIZES } from '@/lib/sizes';
import { cn } from '@/lib/utils';
import type { ItemDetail, Sale } from '@/types';

/** How many sales are listed before "Show all". */
const SHOWN = 5;

/** "M 1 · L 2": the sizes a sale had pieces in ("No size" for a total). */
function sizesText(sale: Sale): string {
    const sizes = SIZES.filter((size) => sale.quantities[size.key] > 0).map(
        (size) => `${size.short} ${sale.quantities[size.key]}`,
    );
    if (sale.no_size > 0) {
        sizes.push(sizes.length ? `no size ${sale.no_size}` : 'No size');
    }

    return sizes.join(' · ');
}

/**
 * An item's recorded sales: sold and left per size, and each sale (newest
 * first), with Record sale for users who may record sales.
 */
export default function ItemSales({ item }: { item: ItemDetail }) {
    const can = useCan();
    const [showAll, setShowAll] = useState(false);
    const sales = showAll ? item.sales : item.sales.slice(0, SHOWN);
    const left = item.quantity - item.sold_total;
    const soldPercent =
        item.quantity > 0
            ? Math.round((item.sold_total / item.quantity) * 1000) / 10
            : 0;
    // What the sold pieces bring in, at the item's selling price.
    const money = useMoney();
    const showValue = can('profit') && item.cost.selling_price !== undefined;
    const price = item.cost.selling_price ?? 0;
    const salesValue = price * item.sold_total;

    // Pieces left after each sale: sales are newest first, so the newest
    // leaves `left`, and each older one left that plus the sales after it.
    const leftAfter = new Map<number, number>();
    item.sales.reduce((remaining, sale) => {
        leftAfter.set(sale.id, remaining);

        return remaining + sale.pieces;
    }, left);

    return (
        <PanelSection
            tone="sales"
            icon={ShoppingBag}
            title="Sales"
            summary={`${item.sold_total} sold · ${left} left`}
            action={
                can('sales') && (
                    <SaleFormDialog
                        item={item}
                        trigger={
                            <Button size="sm">
                                <Plus /> Record sale
                            </Button>
                        }
                    />
                )
            }
        >
            <div className="space-y-4 p-4">
                <div className="grid grid-cols-[repeat(auto-fit,minmax(7.5rem,1fr))] gap-2">
                    <Figure label="Made" value={String(item.quantity)} />
                    <Figure
                        label="Sold"
                        value={String(item.sold_total)}
                        detail={`${soldPercent}% of made`}
                        tone="positive"
                    />
                    <Figure
                        label="Left"
                        value={String(left)}
                        detail={left < 0 ? 'More sold than made' : 'In stock'}
                        tone={left < 0 ? 'warning' : undefined}
                    />
                    {showValue && (
                        <Figure
                            label="Sold for"
                            value={money(salesValue)}
                            detail={`${item.sold_total} × ${money(price)}`}
                        />
                    )}
                </div>

                <div
                    className="h-2 w-full overflow-hidden rounded-full bg-muted"
                    role="img"
                    aria-label={`${item.sold_total} of ${item.quantity} sold`}
                >
                    <div
                        className="h-full rounded-full bg-positive"
                        style={{ width: `${Math.min(100, soldPercent)}%` }}
                    />
                </div>

                <div className="grid grid-cols-[repeat(auto-fit,minmax(6.5rem,1fr))] gap-2">
                    {SIZES.filter(
                        (size) =>
                            item.quantities[size.key] > 0 ||
                            item.sold[size.key] > 0,
                    ).map((size) => {
                        const sizeLeft =
                            item.quantities[size.key] - item.sold[size.key];

                        return (
                            <div
                                key={size.key}
                                className="rounded-lg border px-3 py-2 text-sm"
                            >
                                <p className="text-xs text-muted-foreground">
                                    {size.label}
                                </p>
                                <p className="tabular-nums">
                                    <span className="font-semibold">
                                        {item.sold[size.key]}
                                    </span>{' '}
                                    sold
                                </p>
                                <p
                                    className={cn(
                                        'text-xs text-muted-foreground tabular-nums',
                                        sizeLeft < 0 && 'text-warning',
                                    )}
                                >
                                    {sizeLeft} of {item.quantities[size.key]}{' '}
                                    left
                                </p>
                            </div>
                        );
                    })}
                    {item.sold_no_size > 0 && (
                        <div className="rounded-lg border border-dashed px-3 py-2 text-sm">
                            <p className="text-xs text-muted-foreground">
                                No size given
                            </p>
                            <p className="tabular-nums">
                                <span className="font-semibold">
                                    {item.sold_no_size}
                                </span>{' '}
                                sold
                            </p>
                            <p className="text-xs text-muted-foreground">
                                Counted in Left
                            </p>
                        </div>
                    )}
                </div>
            </div>

            {item.sales.length === 0 ? (
                <p className="border-t px-4 py-3 text-sm text-muted-foreground">
                    No sales recorded yet.
                    {can('sales') && ' Use Record sale when pieces are sold.'}
                </p>
            ) : (
                <ul className="divide-y border-t px-4 py-1">
                    {sales.map((sale) => (
                        <li
                            key={sale.id}
                            className="flex items-center gap-3 py-2 text-sm"
                        >
                            <span className="w-28 shrink-0 font-medium">
                                {formatDate(sale.sold_on)}
                            </span>
                            <span className="w-24 shrink-0 font-semibold tabular-nums">
                                {sale.pieces}{' '}
                                {sale.pieces === 1 ? 'piece' : 'pieces'}
                            </span>
                            <span className="min-w-0 flex-1 truncate text-muted-foreground">
                                {sizesText(sale)}
                                {sale.note && ` · ${sale.note}`}
                            </span>
                            {showValue && (
                                <span className="shrink-0 tabular-nums">
                                    {money(price * sale.pieces)}
                                </span>
                            )}
                            <span
                                className={cn(
                                    'shrink-0 rounded-md bg-muted px-2 py-0.5 text-xs tabular-nums',
                                    (leftAfter.get(sale.id) ?? 0) < 0 &&
                                        'text-warning',
                                )}
                                title="Pieces left after this sale"
                            >
                                {leftAfter.get(sale.id)} left
                            </span>
                            {can('sales') && (
                                <span className="flex shrink-0">
                                    <SaleFormDialog
                                        item={item}
                                        sale={sale}
                                        trigger={
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label={`Change the sale of ${formatDate(sale.sold_on)}`}
                                            >
                                                <Pencil />
                                            </Button>
                                        }
                                    />
                                    <ConfirmDeleteButton
                                        action={() =>
                                            api.sales.delete(item.id, sale.id)
                                        }
                                        success="Sale deleted."
                                        title="Delete this sale?"
                                        description={`${sale.pieces} ${sale.pieces === 1 ? 'piece' : 'pieces'} sold on ${formatDate(sale.sold_on)} will be removed from the sales report.`}
                                    />
                                </span>
                            )}
                        </li>
                    ))}
                </ul>
            )}
            {item.sales.length > SHOWN && (
                <div className="border-t p-1 text-center">
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setShowAll(!showAll)}
                    >
                        {showAll
                            ? 'Show fewer'
                            : `Show all ${item.sales.length} sales`}
                    </Button>
                </div>
            )}
        </PanelSection>
    );
}

/** A labelled figure: a small label, a big value and a line of detail. */
function Figure({
    label,
    value,
    detail,
    tone,
}: {
    label: string;
    value: string;
    detail?: string;
    tone?: 'positive' | 'warning';
}) {
    return (
        <div className="rounded-lg border bg-card p-3">
            <p className="text-xs text-muted-foreground">{label}</p>
            <p
                className={cn(
                    'text-xl font-semibold tracking-tight tabular-nums',
                    tone === 'positive' && 'text-positive',
                    tone === 'warning' && 'text-warning',
                )}
            >
                {value}
            </p>
            {detail && (
                <p className="text-xs text-muted-foreground">{detail}</p>
            )}
        </div>
    );
}
