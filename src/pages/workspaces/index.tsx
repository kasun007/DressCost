import { Head } from '@/lib/router';
import { useCan } from '@/lib/auth';
import { FolderKanban, Pencil, Plus, Shirt } from 'lucide-react';
import Heading from '@/components/heading';
import SummaryCard from '@/components/summary-card';
import { Button } from '@/components/ui/button';
import WorkspaceFormDialog from '@/components/workspace-form-dialog';
import { index, show } from '@/routes/workspaces';
import type { WorkspaceSummary } from '@/types';

export default function WorkspacesIndex({
    workspaces,
}: {
    workspaces: WorkspaceSummary[];
}) {
    const can = useCan();

    return (
        <>
            <Head title="Workspaces" />

            <div className="space-y-6 p-4 md:p-6">
                <div className="flex items-start justify-between gap-4">
                    <Heading
                        title="Workspaces"
                        description="A workspace holds projects, and each project holds the items you cost."
                    />
                    {can('workspaces') && (
                        <WorkspaceFormDialog
                            trigger={
                                <Button>
                                    <Plus /> New workspace
                                </Button>
                            }
                        />
                    )}
                </div>

                {workspaces.length === 0 ? (
                    <p className="rounded-xl border border-dashed bg-card p-8 text-center text-sm text-muted-foreground">
                        No workspaces yet. Create one, such as 2026 Fashion,
                        then add projects to it.
                    </p>
                ) : (
                    <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                        {workspaces.map((workspace, index) => (
                            <SummaryCard
                                key={workspace.id}
                                index={index}
                                href={show(workspace.id)}
                                name={workspace.name}
                                description={workspace.description}
                                action={
                                    can('workspaces') && (
                                        <WorkspaceFormDialog
                                            workspace={workspace}
                                            trigger={
                                                <Button
                                                    variant="ghost"
                                                    size="icon"
                                                    className="size-8"
                                                    aria-label={`Rename ${workspace.name}`}
                                                    title="Rename"
                                                >
                                                    <Pencil />
                                                </Button>
                                            }
                                        />
                                    )
                                }
                                stats={[
                                    {
                                        label: 'Projects',
                                        value: String(workspace.projects_count),
                                        icon: FolderKanban,
                                        tone: 'projects',
                                    },
                                    {
                                        label: 'Items',
                                        value: String(workspace.items_count),
                                        icon: Shirt,
                                        tone: 'items',
                                    },
                                ]}
                            />
                        ))}
                    </div>
                )}
            </div>
        </>
    );
}

WorkspacesIndex.layout = {
    breadcrumbs: [{ title: 'Workspaces', href: index() }],
};
