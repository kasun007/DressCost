import { useState } from 'react';
import Section, {
    Note,
    percent,
    ShareBar,
    Stat,
} from '@/components/reports/section';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from '@/components/ui/select';
import {
    Table,
    TableBody,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { useMoney } from '@/hooks/use-money';
import { useCan } from '@/lib/auth';
import { Link } from '@/lib/router';
import { index as materialsIndex } from '@/routes/materials';
import { show as showProject } from '@/routes/projects';
import type {
    MaterialUsage,
    ProfitItem,
    ProfitRow,
    UnusedMaterial,
} from '@/types';

type Props = {
    materials: MaterialUsage[];
    unused: UnusedMaterial[];
    rows: ProfitRow[];
    items: ProfitItem[];
    splitLabel: string;
    /** The costing type filter, if it leaves out materials. */
    hiddenBy: string | null;
};

const ALL = 'all';
const QUICK_CHANGES = [-10, 5, 10, 20];

/**
 * Materials: a "what if prices change" calculator, what is used and its
 * share, how much each row and item depends on materials, and unused materials.
 */
export default function MaterialsReport({
    materials,
    unused,
    rows,
    items,
    splitLabel,
    hiddenBy,
}: Props) {
    return (
        <div className="space-y-8">
            {hiddenBy ? (
                <Note>
                    Only {hiddenBy} costs are counted, so there are no material
                    costs to show. Clear the costing type filter to see them.
                </Note>
            ) : (
                <>
                    {materials.length > 0 && (
                        <PriceChange materials={materials} />
                    )}
                    {materials.length > 0 && (
                        <Section
                            title="Materials used"
                            description="How much of each material these items use, most expensive first."
                        >
                            <MaterialsTable materials={materials} />
                        </Section>
                    )}
                    <MaterialShare
                        rows={rows}
                        items={items}
                        splitLabel={splitLabel}
                    />
                </>
            )}

            <Section
                title="Materials not in use"
                description="Materials that no item uses. Remove them to keep the list tidy, or keep them for later."
            >
                {unused.length === 0 ? (
                    <p className="rounded-xl border border-dashed bg-card p-6 text-center text-sm text-muted-foreground">
                        Every material is used by at least one item.
                    </p>
                ) : (
                    <div className="rounded-xl border bg-card">
                        <ul className="divide-y">
                            {unused.map((material) => (
                                <UnusedRow
                                    key={material.id}
                                    material={material}
                                />
                            ))}
                        </ul>
                        <div className="border-t p-3 text-right">
                            <Button variant="outline" size="sm" asChild>
                                <Link href={materialsIndex()}>
                                    Open materials
                                </Link>
                            </Button>
                        </div>
                    </div>
                )}
            </Section>
        </div>
    );
}

function UnusedRow({ material }: { material: UnusedMaterial }) {
    const money = useMoney();

    return (
        <li className="flex items-center justify-between gap-4 px-4 py-2.5 text-sm">
            <span className="font-medium">{material.name}</span>
            <span className="text-muted-foreground tabular-nums">
                {money(material.unit_price)} per {material.unit}
            </span>
        </li>
    );
}

/**
 * What a price change on one material (or all of them) would do: the extra
 * cost, the profit lost if selling prices stay, or the price rise if margins
 * stay, and which projects are affected.
 */
function PriceChange({ materials }: { materials: MaterialUsage[] }) {
    const money = useMoney();
    const canSeeProfit = useCan()('profit');
    const [picked, setMaterialId] = useState<string>(String(materials[0].id));
    const [change, setChange] = useState('10');

    // Filters can drop the picked material; fall back to the first one.
    const materialId =
        picked === ALL || materials.some((m) => String(m.id) === picked)
            ? picked
            : String(materials[0].id);

    const chosen =
        materialId === ALL
            ? materials
            : materials.filter((m) => String(m.id) === materialId);
    const rate = (Number(change) || 0) / 100;

    const cost = chosen.reduce((sum, m) => sum + m.cost, 0);
    const selling = chosen.reduce((sum, m) => sum + (m.selling ?? 0), 0);
    const extraCost = cost * rate;
    const extraSelling = selling * rate;

    // Affected projects, the biggest change first.
    const projects = new Map<
        number,
        { id: number; name: string; cost: number; selling: number }
    >();
    chosen.forEach((m) =>
        m.projects.forEach((p) => {
            const current = projects.get(p.id) ?? { ...p, cost: 0, selling: 0 };
            current.cost += p.cost;
            current.selling += p.selling ?? 0;
            projects.set(p.id, current);
        }),
    );
    const affected = [...projects.values()].sort((a, b) => b.cost - a.cost);

    const name = materialId === ALL ? 'all materials' : (chosen[0]?.name ?? '');
    const direction = rate >= 0 ? 'up' : 'down';
    const signed = (amount: number) =>
        `${amount > 0 ? '+' : amount < 0 ? '−' : ''}${money(Math.abs(amount))}`;

    return (
        <Section
            title="What if a material's price changes?"
            description="Pick a material and a change in its price to see what it does to these items' costs."
        >
            <div className="space-y-4 rounded-xl border bg-card p-4">
                <div className="flex flex-wrap items-end gap-4">
                    <div className="grid min-w-56 flex-1 gap-2 sm:flex-none">
                        <Label htmlFor="what-if-material">Material</Label>
                        <Select
                            value={materialId}
                            onValueChange={setMaterialId}
                        >
                            <SelectTrigger
                                id="what-if-material"
                                className="w-full sm:w-64"
                            >
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectItem value={ALL}>
                                    All materials
                                </SelectItem>
                                {materials.map((m) => (
                                    <SelectItem key={m.id} value={String(m.id)}>
                                        {m.name}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    </div>
                    <div className="grid gap-2">
                        <Label htmlFor="what-if-change">Price change (%)</Label>
                        <Input
                            id="what-if-change"
                            type="number"
                            step="1"
                            className="w-28"
                            value={change}
                            onChange={(e) => setChange(e.target.value)}
                        />
                    </div>
                    <div className="flex gap-1.5">
                        {QUICK_CHANGES.map((value) => (
                            <Button
                                key={value}
                                type="button"
                                size="sm"
                                variant={
                                    Number(change) === value
                                        ? 'secondary'
                                        : 'ghost'
                                }
                                onClick={() => setChange(String(value))}
                            >
                                {value > 0 ? '+' : ''}
                                {value}%
                            </Button>
                        ))}
                    </div>
                </div>

                <div
                    className={
                        canSeeProfit
                            ? 'grid gap-4 md:grid-cols-3'
                            : 'grid gap-4 md:grid-cols-2'
                    }
                >
                    <Stat
                        label={`Costs go ${direction} by`}
                        value={signed(extraCost)}
                        detail={`${name} costs ${money(cost)} now`}
                        tone={extraCost > 0 ? 'negative' : undefined}
                    />
                    <Stat
                        label="If you keep your selling prices"
                        value={signed(-extraCost)}
                        detail="Change in profit"
                        tone={extraCost > 0 ? 'negative' : 'positive'}
                    />
                    {canSeeProfit && (
                        <Stat
                            label="If you keep your margins"
                            value={signed(extraSelling)}
                            detail="Change in selling prices"
                        />
                    )}
                </div>

                {affected.length > 0 && (
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead className="pl-4">
                                        Project affected
                                    </TableHead>
                                    <TableHead className="text-right">
                                        Cost of {name} now
                                    </TableHead>
                                    <TableHead className="text-right">
                                        Extra cost
                                    </TableHead>
                                    {canSeeProfit && (
                                        <TableHead className="pr-4 text-right">
                                            Extra selling price
                                        </TableHead>
                                    )}
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {affected.map((project) => (
                                    <TableRow key={project.id}>
                                        <TableCell className="pl-4">
                                            <Link
                                                href={showProject(project.id)}
                                                className="font-medium text-primary underline-offset-4 hover:underline"
                                            >
                                                {project.name}
                                            </Link>
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {money(project.cost)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {signed(project.cost * rate)}
                                        </TableCell>
                                        {canSeeProfit && (
                                            <TableCell className="pr-4 text-right tabular-nums">
                                                {signed(project.selling * rate)}
                                            </TableCell>
                                        )}
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                )}
            </div>
        </Section>
    );
}

function MaterialsTable({ materials }: { materials: MaterialUsage[] }) {
    const money = useMoney();

    return (
        <div className="overflow-x-auto rounded-xl border bg-card">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead className="pl-4">Material</TableHead>
                        <TableHead className="text-right">
                            Quantity used
                        </TableHead>
                        <TableHead className="text-right">
                            Price per unit
                        </TableHead>
                        <TableHead className="text-right">
                            Total spend
                        </TableHead>
                        <TableHead className="w-44 pr-4 text-right">
                            Share of spend
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {materials.map((material) => (
                        <TableRow key={material.id}>
                            <TableCell className="pl-4 font-medium">
                                {material.name}
                            </TableCell>
                            <TableCell className="text-right tabular-nums">
                                {material.quantity} {material.unit}
                            </TableCell>
                            <TableCell className="text-right tabular-nums">
                                {money(material.unit_price)}
                            </TableCell>
                            <TableCell className="text-right tabular-nums">
                                {money(material.cost)}
                            </TableCell>
                            <TableCell className="pr-4">
                                <div className="flex items-center justify-end gap-2">
                                    <ShareBar share={material.share} />
                                    <span className="w-12 text-right tabular-nums">
                                        {percent(material.share)}
                                    </span>
                                </div>
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
        </div>
    );
}

/** Two-part bar: materials (brand colour) against other costs (muted). */
function SplitBar({ share }: { share: number }) {
    return (
        <div
            className="flex h-2 w-full min-w-24 gap-0.5 overflow-hidden rounded-full"
            role="img"
            aria-label={`${percent(share)} materials`}
        >
            <div className="h-full bg-chart-1" style={{ width: `${share}%` }} />
            <div className="h-full flex-1 bg-muted-foreground/30" />
        </div>
    );
}

/**
 * How much of each row's and item's cost is materials rather than labour
 * and other costs.
 */
function MaterialShare({
    rows,
    items,
    splitLabel,
}: {
    rows: ProfitRow[];
    items: ProfitItem[];
    splitLabel: string;
}) {
    const money = useMoney();
    const [order, setOrder] = useState<'most' | 'least'>('most');
    const shown = (order === 'most' ? items : [...items].reverse()).slice(0, 8);

    const legend = (
        <div className="flex items-center gap-4 text-xs text-muted-foreground">
            <span className="flex items-center gap-1.5">
                <span className="size-2.5 rounded-sm bg-chart-1" /> Materials
            </span>
            <span className="flex items-center gap-1.5">
                <span className="size-2.5 rounded-sm bg-muted-foreground/30" />{' '}
                Other costs
            </span>
        </div>
    );

    return (
        <div className="grid gap-8 xl:grid-cols-2">
            <Section
                title="Materials or labour?"
                description={`How much of the cost of ${splitLabel} is materials.`}
                action={legend}
            >
                <ul className="space-y-3 rounded-xl border bg-card p-4">
                    {rows.map((row) => (
                        <li
                            key={`${row.kind}-${row.id}`}
                            className="space-y-1.5"
                        >
                            <div className="flex items-baseline justify-between gap-3 text-sm">
                                <span className="truncate font-medium">
                                    {row.name}
                                </span>
                                <span className="shrink-0 text-xs text-muted-foreground tabular-nums">
                                    {money(row.material_cost)} materials ·{' '}
                                    {money(row.other_cost)} other ·{' '}
                                    <span className="font-medium text-foreground">
                                        {percent(row.material_share)}
                                    </span>
                                </span>
                            </div>
                            <SplitBar share={row.material_share} />
                        </li>
                    ))}
                </ul>
            </Section>

            <Section
                title="Items by material share"
                description="Which items depend most (or least) on materials."
                action={
                    <ToggleGroup
                        type="single"
                        variant="outline"
                        size="sm"
                        value={order}
                        onValueChange={(value) =>
                            value && setOrder(value as 'most' | 'least')
                        }
                    >
                        <ToggleGroupItem value="most" className="px-3">
                            Most materials
                        </ToggleGroupItem>
                        <ToggleGroupItem value="least" className="px-3">
                            Least materials
                        </ToggleGroupItem>
                    </ToggleGroup>
                }
            >
                <ul className="space-y-3 rounded-xl border bg-card p-4">
                    {shown.map((item) => (
                        <li key={item.id} className="space-y-1.5">
                            <div className="flex items-baseline justify-between gap-3 text-sm">
                                <Link
                                    href={showProject(item.project_id)}
                                    className="truncate font-medium underline-offset-4 hover:underline"
                                    title={item.project_name}
                                >
                                    {item.name}
                                </Link>
                                <span className="shrink-0 text-xs font-medium tabular-nums">
                                    {percent(item.material_share)}
                                </span>
                            </div>
                            <SplitBar share={item.material_share} />
                        </li>
                    ))}
                </ul>
            </Section>
        </div>
    );
}
