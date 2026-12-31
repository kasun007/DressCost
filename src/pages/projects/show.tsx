import { Head, Link } from '@/lib/router';
import { useCan } from '@/lib/auth';
import type { CSSProperties, ReactNode } from 'react';
import { Pencil, Plus } from 'lucide-react';
import ConfirmDeleteButton from '@/components/confirm-delete-button';
import CostSummaryCards from '@/components/cost-summary-cards';
import Heading from '@/components/heading';
import ItemCostPanel from '@/components/item-cost-panel';
import ProjectFormDialog from '@/components/project-form-dialog';
import ExportMenu from '@/components/export-menu';
import {
    Accordion,
    AccordionContent,
    AccordionItem,
    AccordionTrigger,
} from '@/components/ui/accordion';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useMoney } from '@/hooks/use-money';
import { api } from '@/lib/api';
import { formatDate } from '@/lib/dates';
import { toLabel } from '@/lib/labels';
import { accentAt, tint } from '@/lib/tones';
import { cn } from '@/lib/utils';
import { create as createItem } from '@/routes/items';
import { show } from '@/routes/projects';
import {
    index as workspacesIndex,
    show as showWorkspace,
} from '@/routes/workspaces';
import type { ItemDetail, Option, Project } from '@/types';

type Props = {
    project: Project;
    workspace: Option;
    items: ItemDetail[];
    /** The project's total cost; selling price and profit are shown per item. */
    totalCost: number;
    workspaceOptions: Option[];
};

export default function ProjectShow({
    project,
    workspace,
    items,
    totalCost,
    workspaceOptions,
}: Props) {
    const money = useMoney();
    const can = useCan();

    const addItemButton = can('items') && (
        <Button asChild>
            <Link href={createItem(project.id)}>
                <Plus /> Add item
            </Link>
        </Button>
    );

    return (
        <>
            <Head title={project.name} />

            <div className="space-y-6 p-4 md:p-6">
                <div className="flex flex-wrap items-start justify-between gap-4">
                    <Heading
                        title={project.name}
                        description={project.description ?? undefined}
                    />
                    <div className="flex gap-2">
                        {can('export') && (
                            <>
                                <ExportMenu
                                    label="Stock & sales"
                                    onExport={(format, delivery, anchor) =>
                                        api.projects.exportStock(
                                            project.id,
                                            format,
                                            delivery,
                                            anchor,
                                        )
                                    }
                                />
                                <ExportMenu
                                    label="Costing"
                                    onExport={(format, delivery, anchor) =>
                                        api.projects.export(
                                            project.id,
                                            format,
                                            delivery,
                                            anchor,
                                        )
                                    }
                                />
                            </>
                        )}
                        {can('workspaces') && (
                            <>
                                <ProjectFormDialog
                                    project={project}
                                    workspaceId={workspace.id}
                                    workspaces={workspaceOptions}
                                    trigger={
                                        <Button variant="outline">
                                            <Pencil /> Edit
                                        </Button>
                                    }
                                />
                                <ConfirmDeleteButton
                                    action={() =>
                                        api.projects.delete(project.id)
                                    }
                                    success="Project deleted."
                                    redirect={showWorkspace(workspace.id)}
                                    title={`Delete ${project.name}?`}
                                    description="The project and all of its items will be permanently deleted."
                                    label="Delete"
                                />
                            </>
                        )}
                    </div>
                </div>

                <CostSummaryCards
                    cost={{
                        total_cost: totalCost,
                        selling_price: null,
                        profit: null,
                    }}
                />

                {items.length === 0 && (
                    <div className="rounded-xl border border-dashed bg-card p-8 text-center">
                        <p className="text-sm text-muted-foreground">
                            No items yet. Add a dress, or start from an item you
                            have saved before.
                        </p>
                        <div className="mt-4">{addItemButton}</div>
                    </div>
                )}

                {items.length > 0 && (
                    <section className="space-y-3">
                        <div className="flex items-center justify-between gap-4">
                            <div>
                                <h3 className="text-lg font-semibold">Items</h3>
                                <p className="text-sm text-muted-foreground">
                                    Select an item to see its full cost
                                    breakdown.
                                </p>
                            </div>
                            {addItemButton}
                        </div>

                        {
                            <Accordion type="multiple" className="space-y-3">
                                {items.map((item, index) => (
                                    <AccordionItem
                                        key={item.id}
                                        value={String(item.id)}
                                        className="relative overflow-hidden rounded-xl border bg-card shadow-soft last:border-b data-[state=open]:bg-[var(--accent-tint)]"
                                        style={
                                            {
                                                '--accent': accentAt(index),
                                                '--accent-tint': tint(
                                                    accentAt(index),
                                                    6,
                                                ),
                                            } as CSSProperties
                                        }
                                    >
                                        <span
                                            aria-hidden
                                            className="absolute inset-y-0 left-0 w-1.5 bg-[var(--accent)]"
                                        />
                                        <AccordionTrigger className="items-center pr-4 pl-5 hover:no-underline md:pr-5 md:pl-6">
                                            <span
                                                aria-hidden
                                                className="flex size-9 shrink-0 items-center justify-center rounded-lg text-sm font-semibold text-[var(--accent)]"
                                                style={{
                                                    backgroundColor: tint(
                                                        accentAt(index),
                                                        15,
                                                    ),
                                                }}
                                            >
                                                {item.name
                                                    .trim()
                                                    .charAt(0)
                                                    .toUpperCase()}
                                            </span>
                                            <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1">
                                                <span className="font-semibold">
                                                    {item.name}
                                                </span>
                                                <Badge variant="secondary">
                                                    {toLabel(item.type)}
                                                </Badge>
                                                <span className="text-xs font-normal text-muted-foreground">
                                                    Saved{' '}
                                                    {formatDate(item.saved_on)}
                                                </span>
                                            </div>
                                            <SoldFigure item={item} />
                                            <RowFigure
                                                label="Total cost"
                                                className="hidden sm:block"
                                            >
                                                {money(
                                                    item.all_pieces.total_cost,
                                                )}
                                            </RowFigure>
                                            {can('profit') && (
                                                <>
                                                    <RowFigure
                                                        label="Profit"
                                                        className="hidden text-positive md:block"
                                                    >
                                                        {money(
                                                            item.all_pieces
                                                                .profit,
                                                        )}
                                                    </RowFigure>
                                                    <RowFigure
                                                        label="Selling value"
                                                        className="w-32 font-semibold"
                                                    >
                                                        {money(
                                                            item.all_pieces
                                                                .selling_price,
                                                        )}
                                                    </RowFigure>
                                                </>
                                            )}
                                        </AccordionTrigger>
                                        <AccordionContent className="pr-4 pl-5 md:pr-5 md:pl-6">
                                            <ItemCostPanel
                                                projectId={project.id}
                                                item={item}
                                            />
                                        </AccordionContent>
                                    </AccordionItem>
                                ))}
                            </Accordion>
                        }
                    </section>
                )}
            </div>
        </>
    );
}

/** "Sold 12 of 45" over a thin bar, and what is left, in an item row. */
function SoldFigure({ item }: { item: ItemDetail }) {
    const left = item.quantity - item.sold_total;
    const percent =
        item.quantity > 0 ? (item.sold_total / item.quantity) * 100 : 0;

    return (
        <div className="w-28 text-right">
            <p className="text-xs font-normal text-muted-foreground">Sold</p>
            <p className="tabular-nums">
                <span className="font-semibold">{item.sold_total}</span>
                <span className="text-muted-foreground">
                    {' '}
                    of {item.quantity}
                </span>
            </p>
            <div
                aria-hidden
                className="mt-1 ml-auto h-1.5 w-full overflow-hidden rounded-full bg-muted"
            >
                <div
                    className="h-full rounded-full bg-positive"
                    style={{ width: `${Math.min(100, percent)}%` }}
                />
            </div>
            <p
                className={cn(
                    'mt-0.5 text-xs font-normal text-muted-foreground tabular-nums',
                    left < 0 && 'text-warning',
                )}
            >
                {left < 0 ? `${-left} more than made` : `${left} left`}
            </p>
        </div>
    );
}

/** A labelled figure in an item row, e.g. "Total cost" over its amount. */
function RowFigure({
    label,
    className,
    children,
}: {
    label: string;
    className?: string;
    children: ReactNode;
}) {
    return (
        <div className={cn('text-right', className)}>
            <p className="text-xs font-normal text-muted-foreground">{label}</p>
            <p className="tabular-nums">{children}</p>
        </div>
    );
}

ProjectShow.layout = ({ project, workspace }: Props) => ({
    breadcrumbs: [
        { title: 'Workspaces', href: workspacesIndex() },
        { title: workspace.name, href: showWorkspace(workspace.id) },
        { title: project.name, href: show(project.id) },
    ],
});
