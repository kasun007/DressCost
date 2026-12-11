import { Head, Link } from '@/lib/router';
import {
    CalendarRange,
    ChevronRight,
    CircleDollarSign,
    Factory,
    GitCompareArrows,
    LayoutGrid,
    Layers,
    ShoppingBag,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { useState } from 'react';
import CategoryByProjectChart from '@/components/charts/category-by-project-chart';
import CategoryTotals from '@/components/category-totals';
import ExportMenu from '@/components/export-menu';
import Heading from '@/components/heading';
import ProjectTreeTable from '@/components/project-tree-table';
import ReportFilters from '@/components/report-filters';
import ReportHighlights from '@/components/report-highlights';
import MaterialsReport from '@/components/reports/materials-report';
import ProductionReport from '@/components/reports/production-report';
import ProfitReport from '@/components/reports/profit-report';
import SalesReport from '@/components/reports/sales-report';
import Section from '@/components/reports/section';
import TrendsReport from '@/components/reports/trends-report';
import { Button } from '@/components/ui/button';
import {
    Card,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { api } from '@/lib/api';
import { useCan } from '@/lib/auth';
import {
    monthBounds,
    quarterBounds,
    weekBounds,
    yearBounds,
} from '@/lib/date-presets';
import { visitReport } from '@/lib/report-visit';
import { cn } from '@/lib/utils';
import { compare, index } from '@/routes/reports';
import type {
    CategoryTotal,
    MaterialUsage,
    MonthTotal,
    Option,
    ProductionReport as Production,
    ProfitReport as Profit,
    ProjectOption,
    QuarterTotal,
    ReportFilters as Filters,
    ReportLevel,
    ReportNode,
    ReportScope,
    ReportSummary,
    SalesReport as Sales,
    UnusedMaterial,
    YearTotal,
} from '@/types';

type Props = {
    filters: Filters;
    options: {
        workspaces: Option[];
        projects: ProjectOption[];
        categories: string[];
    };
    summary: ReportSummary;
    categories: CategoryTotal[];
    scope: ReportScope | null;
    tree: ReportNode[];
    years: YearTotal[];
    months: MonthTotal[];
    quarters: QuarterTotal[];
    materials: MaterialUsage[];
    unused_materials: UnusedMaterial[];
    profit: Profit;
    production: Production;
    sales: Sales;
};

type Tab =
    'overview' | 'profit' | 'materials' | 'time' | 'production' | 'sales';

const TABS: { key: Tab; label: string; icon: LucideIcon }[] = [
    { key: 'overview', label: 'Overview', icon: LayoutGrid },
    { key: 'profit', label: 'Profit', icon: CircleDollarSign },
    { key: 'materials', label: 'Materials', icon: Layers },
    { key: 'time', label: 'Over time', icon: CalendarRange },
    { key: 'production', label: 'Production', icon: Factory },
    { key: 'sales', label: 'Sales', icon: ShoppingBag },
];

export default function ReportsIndex({
    filters,
    options,
    summary,
    categories,
    scope,
    tree,
    years,
    months,
    quarters,
    materials,
    unused_materials,
    profit,
    production,
    sales,
}: Props) {
    const [chosenTab, setTab] = useState<Tab>('overview');
    const can = useCan();
    // Sales are dated by the day sold, so a date range can hold sales but no
    // items saved in it; then only the Sales tab has something to show.
    const noItems = summary.items_count === 0;
    const tabs = TABS.filter(
        ({ key }) =>
            (key !== 'profit' || can('profit')) &&
            (!noItems || key === 'sales'),
    );
    const tab = tabs.some(({ key }) => key === chosenTab)
        ? chosenTab
        : tabs[0].key;

    const focus = (kind: ReportLevel | null, id: number | null) =>
        visitReport({
            ...filters,
            workspace_id: kind === 'workspace' ? id : null,
            project_id: kind === 'project' ? id : null,
        });
    const showDates = ({ from, to }: { from: string; to: string }) =>
        visitReport({ ...filters, from, to });
    const showType = (name: string) =>
        visitReport({ ...filters, cost_type: name });

    // A costing type filter that leaves out materials.
    const hiddenBy =
        filters.cost_type && filters.cost_type.toLowerCase() !== 'materials'
            ? filters.cost_type
            : null;

    // The level the report splits by: workspaces, a workspace's projects, or a project's items.
    const splitLabel = !scope
        ? 'workspaces'
        : scope.kind === 'workspace'
          ? `the projects in ${scope.name}`
          : `the items in ${scope.name}`;

    return (
        <>
            <Head title="Reports" />

            <div className="space-y-8 p-4 md:p-6">
                <div className="flex flex-wrap items-start justify-between gap-4">
                    <Heading
                        title="Reports"
                        description="Where your costs go, what you make on them, how they change over time, and what sells."
                    />
                    <div className="flex flex-wrap gap-2">
                        <Button variant="outline" asChild>
                            <Link href={compare()}>
                                <GitCompareArrows /> Compare
                            </Link>
                        </Button>
                        {can('export') && (
                            <ExportMenu
                                onExport={(format, delivery, anchor) =>
                                    api.reports.export(
                                        filters,
                                        format,
                                        delivery,
                                        anchor,
                                    )
                                }
                            />
                        )}
                    </div>
                </div>

                <div className="space-y-3">
                    <ReportFilters
                        filters={filters}
                        workspaces={options.workspaces}
                        projects={options.projects}
                        categories={options.categories}
                    />
                    <ScopePath scope={scope} onFocus={focus} />
                    {filters.cost_type && (
                        <p className="text-sm text-muted-foreground">
                            Only {filters.cost_type} costs are counted.
                        </p>
                    )}
                </div>

                {noItems && sales.summary.pieces === 0 ? (
                    <p className="rounded-xl border border-dashed bg-card p-8 text-center text-sm text-muted-foreground">
                        No items match these filters. Try a wider date range or
                        clear the filters.
                    </p>
                ) : (
                    <>
                        <div
                            role="tablist"
                            aria-label="Report sections"
                            className="sticky top-18 z-10 -mx-1 flex gap-1 overflow-x-auto rounded-xl border bg-card/80 p-1 shadow-soft backdrop-blur"
                        >
                            {tabs.map(({ key, label, icon: Icon }) => (
                                <button
                                    key={key}
                                    type="button"
                                    role="tab"
                                    aria-selected={tab === key}
                                    onClick={() => setTab(key)}
                                    className={cn(
                                        'flex shrink-0 items-center gap-2 rounded-lg px-3 py-1.5 text-sm font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground',
                                        tab === key &&
                                            'bg-primary text-primary-foreground hover:bg-primary hover:text-primary-foreground',
                                    )}
                                >
                                    <Icon className="size-4" /> {label}
                                </button>
                            ))}
                        </div>

                        {tab === 'overview' && (
                            <div role="tabpanel" className="space-y-8">
                                <Section
                                    title="At a glance"
                                    description="What stands out in this view."
                                >
                                    <ReportHighlights
                                        summary={summary}
                                        categories={categories}
                                        nodes={tree}
                                    />
                                </Section>

                                <Section
                                    title="Where the money goes"
                                    description={`Each workspace adds up its projects, and each project its items. Click a name to focus the report on it; use the arrow to expand it here.`}
                                >
                                    <ProjectTreeTable
                                        nodes={tree}
                                        categories={options.categories}
                                        onFocus={focus}
                                    />
                                </Section>

                                <Section
                                    title="What the money is spent on"
                                    description={`Costing types across ${splitLabel}.`}
                                >
                                    <div
                                        className={cn(
                                            'grid gap-6',
                                            tree.length > 1 &&
                                                'xl:grid-cols-[22rem_1fr]',
                                        )}
                                    >
                                        <Card>
                                            <CardHeader>
                                                <CardTitle>
                                                    Share by costing type
                                                </CardTitle>
                                                <CardDescription>
                                                    Largest first. Click one to
                                                    show only its costs.
                                                </CardDescription>
                                            </CardHeader>
                                            <CardContent>
                                                <CategoryTotals
                                                    totals={categories}
                                                    categories={
                                                        options.categories
                                                    }
                                                    onSelect={
                                                        filters.cost_type
                                                            ? undefined
                                                            : showType
                                                    }
                                                />
                                            </CardContent>
                                        </Card>

                                        {tree.length > 1 && (
                                            <Card>
                                                <CardHeader>
                                                    <CardTitle>
                                                        Costing types side by
                                                        side
                                                    </CardTitle>
                                                    <CardDescription>
                                                        How each of {splitLabel}{' '}
                                                        splits its cost. Click a
                                                        bar to focus on it.
                                                    </CardDescription>
                                                </CardHeader>
                                                <CardContent>
                                                    <CategoryByProjectChart
                                                        projects={tree}
                                                        categories={
                                                            options.categories
                                                        }
                                                        onSelect={(index) =>
                                                            focus(
                                                                tree[index]
                                                                    .kind,
                                                                tree[index].id,
                                                            )
                                                        }
                                                    />
                                                </CardContent>
                                            </Card>
                                        )}
                                    </div>
                                </Section>
                            </div>
                        )}

                        {tab === 'profit' && can('profit') && (
                            <div role="tabpanel">
                                <ProfitReport
                                    profit={profit}
                                    splitLabel={splitLabel}
                                    costTypeFiltered={!!filters.cost_type}
                                    onFocus={focus}
                                />
                            </div>
                        )}

                        {tab === 'materials' && (
                            <div role="tabpanel">
                                <MaterialsReport
                                    materials={materials}
                                    unused={unused_materials}
                                    rows={profit.rows}
                                    items={profit.material_heavy}
                                    splitLabel={splitLabel}
                                    hiddenBy={hiddenBy}
                                />
                            </div>
                        )}

                        {tab === 'time' && (
                            <div role="tabpanel">
                                <TrendsReport
                                    months={months}
                                    quarters={quarters}
                                    years={years}
                                    categories={options.categories}
                                    onSelectMonth={(month) =>
                                        showDates(monthBounds(month))
                                    }
                                    onSelectQuarter={(quarter) =>
                                        showDates(quarterBounds(quarter))
                                    }
                                    onSelectYear={(year) =>
                                        showDates(yearBounds(year))
                                    }
                                />
                            </div>
                        )}

                        {tab === 'production' && (
                            <div role="tabpanel">
                                <ProductionReport
                                    production={production}
                                    splitLabel={splitLabel}
                                />
                            </div>
                        )}

                        {tab === 'sales' && (
                            <div role="tabpanel">
                                <SalesReport
                                    sales={sales}
                                    onSelectWeek={(week) =>
                                        showDates(weekBounds(week))
                                    }
                                />
                            </div>
                        )}
                    </>
                )}
            </div>
        </>
    );
}

/**
 * What the report is focused on, e.g. "All workspaces › 2026 Fashion ›
 * Summer collection". Each step goes back up.
 */
function ScopePath({
    scope,
    onFocus,
}: {
    scope: ReportScope | null;
    onFocus: (kind: ReportLevel | null, id: number | null) => void;
}) {
    const steps: {
        kind: ReportLevel | null;
        id: number | null;
        name: string;
    }[] = [
        { kind: null, id: null, name: 'All workspaces' },
        ...(scope?.path ?? []),
    ];

    return (
        <nav
            aria-label="Report focus"
            className="flex flex-wrap items-center gap-1 text-sm"
        >
            <span className="mr-1 text-muted-foreground">Showing</span>
            {steps.map((step, i) => {
                const isCurrent = i === steps.length - 1;

                return (
                    <span
                        key={`${step.kind}-${step.id}`}
                        className="flex items-center gap-1"
                    >
                        {i > 0 && (
                            <ChevronRight
                                className="size-3.5 text-muted-foreground"
                                aria-hidden
                            />
                        )}
                        {isCurrent ? (
                            <span
                                className="rounded-md bg-secondary px-2 py-0.5 font-semibold text-secondary-foreground"
                                aria-current="page"
                            >
                                {step.name}
                            </span>
                        ) : (
                            <button
                                type="button"
                                onClick={() => onFocus(step.kind, step.id)}
                                className="rounded-md px-2 py-0.5 text-primary underline-offset-4 hover:underline"
                            >
                                {step.name}
                            </button>
                        )}
                    </span>
                );
            })}
        </nav>
    );
}

ReportsIndex.layout = {
    breadcrumbs: [{ title: 'Reports', href: index() }],
};
