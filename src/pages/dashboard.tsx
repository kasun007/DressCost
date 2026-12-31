import { Head, Link } from '@/lib/router';
import {
    ArrowUpRight,
    Briefcase,
    FolderKanban,
    Layers,
    Shirt,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import CategoryTotals from '@/components/category-totals';
import CostByYear from '@/components/cost-by-year';
import { Button } from '@/components/ui/button';
import {
    Card,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { useMoney } from '@/hooks/use-money';
import { formatDate } from '@/lib/dates';
import { dashboard } from '@/routes';
import { show } from '@/routes/projects';
import { index as reportsIndex } from '@/routes/reports';
import { index as workspacesIndex } from '@/routes/workspaces';
import type { CategoryTotal, ProjectBreakdown, YearTotal } from '@/types';

type Props = {
    summary: {
        workspaces_count: number;
        projects_count: number;
        items_count: number;
        pieces_count: number;
        total_cost: number;
    };
    categories: CategoryTotal[];
    categoryNames: string[];
    years: YearTotal[];
    recentProjects: ProjectBreakdown[];
};

export default function Dashboard({
    summary,
    categories,
    categoryNames,
    years,
    recentProjects,
}: Props) {
    const money = useMoney();

    const metrics: { label: string; value: number; icon: LucideIcon }[] = [
        {
            label: 'Workspaces',
            value: summary.workspaces_count,
            icon: Briefcase,
        },
        {
            label: 'Projects',
            value: summary.projects_count,
            icon: FolderKanban,
        },
        { label: 'Items', value: summary.items_count, icon: Layers },
        { label: 'Pieces', value: summary.pieces_count, icon: Shirt },
    ];

    return (
        <>
            <Head title="Dashboard" />

            <div className="space-y-6 p-4 md:p-6">
                <div>
                    <h1 className="text-2xl font-semibold tracking-tight">
                        Dashboard
                    </h1>
                    <p className="text-sm text-muted-foreground">
                        Everything you're costing, at a glance.
                    </p>
                </div>

                <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
                    {/* Hero: the one number the dashboard leads with. */}
                    <section className="col-span-2 flex flex-col justify-between gap-8 rounded-xl bg-navy p-6 text-white shadow-soft lg:row-span-2 lg:p-8">
                        <div className="space-y-1">
                            <p className="text-sm font-medium text-white/70">
                                Total cost of everything you're making
                            </p>
                            <p className="text-4xl font-semibold tracking-tight tabular-nums sm:text-5xl">
                                {money(summary.total_cost)}
                            </p>
                        </div>
                        <div className="flex flex-wrap items-end justify-between gap-4">
                            <p className="text-sm text-white/70">
                                {summary.pieces_count.toLocaleString('en-GB')}{' '}
                                pieces across {summary.items_count} items in{' '}
                                {summary.projects_count} projects
                            </p>
                            <Button
                                asChild
                                size="sm"
                                className="bg-white text-navy hover:bg-white/90"
                            >
                                <Link href={reportsIndex()}>
                                    Open reports <ArrowUpRight />
                                </Link>
                            </Button>
                        </div>
                    </section>

                    {metrics.map((metric) => (
                        <Card key={metric.label} className="gap-3 p-5">
                            <span className="flex size-9 items-center justify-center rounded-lg bg-brand-soft text-brand-text">
                                <metric.icon className="size-5" aria-hidden />
                            </span>
                            <div>
                                <p className="text-2xl font-semibold tracking-tight tabular-nums">
                                    {metric.value.toLocaleString('en-GB')}
                                </p>
                                <p className="text-sm text-muted-foreground">
                                    {metric.label}
                                </p>
                            </div>
                        </Card>
                    ))}

                    <Card className="col-span-2">
                        <CardHeader>
                            <CardTitle>Cost by year</CardTitle>
                            <CardDescription>
                                By the year items were saved.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            <CostByYear years={years} />
                        </CardContent>
                    </Card>

                    <Card className="col-span-2">
                        <CardHeader>
                            <CardTitle>What the money is spent on</CardTitle>
                            <CardDescription>
                                Share of total cost by costing type.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            <CategoryTotals
                                totals={categories}
                                categories={categoryNames}
                            />
                        </CardContent>
                    </Card>

                    <Card className="col-span-2 lg:col-span-4">
                        <CardHeader className="flex flex-row items-start justify-between gap-4">
                            <div className="space-y-1.5">
                                <CardTitle>Recent projects</CardTitle>
                                <CardDescription>
                                    Most recently updated first.
                                </CardDescription>
                            </div>
                            <Button variant="ghost" size="sm" asChild>
                                <Link href={workspacesIndex()}>
                                    All workspaces
                                </Link>
                            </Button>
                        </CardHeader>
                        <CardContent>
                            {recentProjects.length === 0 ? (
                                <p className="py-6 text-center text-sm text-muted-foreground">
                                    No projects yet.{' '}
                                    <Link
                                        href={workspacesIndex()}
                                        className="font-medium text-brand-text underline underline-offset-4"
                                    >
                                        Create your first workspace
                                    </Link>
                                    .
                                </p>
                            ) : (
                                <ul className="-mx-2 divide-y">
                                    {recentProjects.map((project) => (
                                        <li key={project.id}>
                                            <Link
                                                href={show(project.id)}
                                                className="flex items-center justify-between gap-4 rounded-lg px-2 py-3 transition-colors duration-150 hover:bg-muted"
                                            >
                                                <div className="min-w-0">
                                                    <p className="truncate font-medium">
                                                        {project.name}
                                                    </p>
                                                    <p className="text-xs text-muted-foreground">
                                                        {project.items_count}{' '}
                                                        items
                                                        {project.last_saved_on &&
                                                            `, last item saved ${formatDate(project.last_saved_on)}`}
                                                    </p>
                                                </div>
                                                <span className="text-sm font-semibold tabular-nums">
                                                    {money(project.total_cost)}
                                                </span>
                                            </Link>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </CardContent>
                    </Card>
                </div>
            </div>
        </>
    );
}

Dashboard.layout = {
    breadcrumbs: [
        {
            title: 'Dashboard',
            href: dashboard(),
        },
    ],
};
