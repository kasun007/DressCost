import { Calculator, Layers, Pencil, Receipt } from 'lucide-react';
import CostSummaryPanel from '@/components/cost-summary-panel';
import PanelSection from '@/components/panel-section';
import { useCan } from '@/lib/auth';
import ConfirmDeleteButton from '@/components/confirm-delete-button';
import ItemSales from '@/components/item-sales';
import { Button } from '@/components/ui/button';
import { useMoney } from '@/hooks/use-money';
import { SIZES } from '@/lib/sizes';
import { cn } from '@/lib/utils';
import type { ItemDetail } from '@/types';
import { api } from '@/lib/api';
import { Link } from '@/lib/router';
import { edit } from '@/routes/items';

type Props = {
    item: ItemDetail;
    /** Needed for the edit and delete buttons; leave out for a read-only view. */
    projectId?: number;
};

/**
 * Every costing detail of one item: sizes and quantities, material lines,
 * other cost lines, and how they add up per piece and for all pieces.
 */
export default function ItemCostPanel({ projectId, item }: Props) {
    const money = useMoney();
    // Amounts are shown as entered: for one piece, or for all pieces.
    const forAll = item.cost_basis === 'all';
    const basisText = forAll ? `for all ${item.quantity} pieces` : 'per piece';
    const entered = forAll ? item.all_pieces : item.cost;
    const can = useCan();

    return (
        <div className="space-y-4">
            <section className="flex flex-wrap items-center gap-2 text-sm">
                <span className="font-semibold">Quantities to make:</span>
                {SIZES.map((size) => (
                    <span
                        key={size.key}
                        className={cn(
                            'rounded-md border px-2.5 py-1 tabular-nums',
                            item.quantities[size.key] === 0 &&
                                'text-muted-foreground',
                        )}
                    >
                        {size.label}{' '}
                        <span className="font-semibold">
                            {item.quantities[size.key]}
                        </span>
                    </span>
                ))}
                <span className="rounded-md bg-secondary px-2.5 py-1 font-semibold text-secondary-foreground tabular-nums">
                    {item.quantity} pieces in total
                </span>
            </section>

            <div className="space-y-3">
                <PanelSection
                    title={
                        <>
                            Materials{' '}
                            <span className="font-normal text-muted-foreground">
                                · {basisText}
                            </span>
                        </>
                    }
                    icon={Layers}
                    tone="materials"
                    summary={money(entered.material_cost)}
                >
                    {item.materials.length === 0 ? (
                        <p className="px-4 py-3 text-sm text-muted-foreground">
                            No materials.
                        </p>
                    ) : (
                        <ul className="divide-y text-sm">
                            {item.materials.map((material) => (
                                <li
                                    key={material.id}
                                    className="flex items-start justify-between gap-3 px-4 py-2.5"
                                >
                                    <div className="min-w-0">
                                        <p className="font-medium break-words">
                                            {material.name}
                                        </p>
                                        <p className="text-xs text-muted-foreground tabular-nums">
                                            {material.quantity} {material.unit}{' '}
                                            × {money(material.unit_price)}
                                        </p>
                                    </div>
                                    <p className="shrink-0 text-right whitespace-nowrap tabular-nums">
                                        {money(material.cost)}
                                    </p>
                                </li>
                            ))}
                            <li className="flex items-start justify-between gap-3 bg-muted/40 px-4 py-2.5 font-semibold">
                                <span className="min-w-0">
                                    Materials total
                                    <span className="block text-xs font-normal text-muted-foreground">
                                        {basisText}
                                    </span>
                                </span>
                                <span className="shrink-0 whitespace-nowrap tabular-nums">
                                    {money(entered.material_cost)}
                                </span>
                            </li>
                        </ul>
                    )}
                </PanelSection>

                <PanelSection
                    title={
                        <>
                            Other costs{' '}
                            <span className="font-normal text-muted-foreground">
                                · {basisText}
                            </span>
                        </>
                    }
                    icon={Receipt}
                    tone="costs"
                    summary={money(entered.other_cost)}
                >
                    {item.costs.length === 0 ? (
                        <p className="px-4 py-3 text-sm text-muted-foreground">
                            No other costs.
                        </p>
                    ) : (
                        <ul className="divide-y text-sm">
                            {item.costs.map((cost) => (
                                <li
                                    key={cost.id}
                                    className="flex items-start justify-between gap-3 px-4 py-2.5"
                                >
                                    <span className="min-w-0 font-medium break-words">
                                        {cost.name}
                                    </span>
                                    <span className="shrink-0 whitespace-nowrap tabular-nums">
                                        {money(cost.amount)}
                                    </span>
                                </li>
                            ))}
                            <li className="flex items-start justify-between gap-3 bg-muted/40 px-4 py-2.5 font-semibold">
                                <span className="min-w-0">
                                    Other costs total
                                    <span className="block text-xs font-normal text-muted-foreground">
                                        {basisText}
                                    </span>
                                </span>
                                <span className="shrink-0 whitespace-nowrap tabular-nums">
                                    {money(entered.other_cost)}
                                </span>
                            </li>
                        </ul>
                    )}
                </PanelSection>

                <PanelSection
                    title="Cost summary"
                    icon={Calculator}
                    tone="summary"
                    defaultOpen
                    summary={
                        can('profit') && item.cost.selling_price !== undefined
                            ? `${money(item.cost.selling_price)} each`
                            : `${money(item.cost.total_cost)} each`
                    }
                    className="bg-secondary/50"
                >
                    <div className="space-y-4 p-4">
                        <CostSummaryPanel item={item} />

                        {projectId !== undefined && can('items') && (
                            <div className="flex gap-2">
                                <Button size="sm" asChild>
                                    <Link href={edit(projectId, item.id)}>
                                        <Pencil /> Edit item
                                    </Link>
                                </Button>
                                <ConfirmDeleteButton
                                    action={() =>
                                        api.items.delete(projectId, item.id)
                                    }
                                    success="Item deleted."
                                    title={`Delete ${item.name}?`}
                                    description="This item and its cost breakdown will be permanently deleted."
                                />
                            </div>
                        )}
                    </div>
                </PanelSection>
                <ItemSales item={item} />
            </div>
        </div>
    );
}
