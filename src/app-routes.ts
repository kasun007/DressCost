import { call, reportFiltersFrom } from '@/lib/api';
import type { RouteDefinition } from '@/lib/router';
import Dashboard from '@/pages/dashboard';
import ItemCreate from '@/pages/items/create';
import ItemEdit from '@/pages/items/edit';
import MaterialsIndex from '@/pages/materials/index';
import ProjectShow from '@/pages/projects/show';
import ReportsCompare from '@/pages/reports/compare';
import ReportsIndex from '@/pages/reports/index';
import Settings from '@/pages/settings';
import UsersIndex from '@/pages/users';
import WorkspacesIndex from '@/pages/workspaces/index';
import WorkspaceShow from '@/pages/workspaces/show';

type Props = Record<string, unknown>;

/** Every screen: its path, page component, and the command that loads its props. */
export const routes: RouteDefinition[] = [
    {
        pattern: '/dashboard',
        page: Dashboard,
        load: () => call<Props>('dashboard_page'),
    },
    {
        pattern: '/workspaces',
        page: WorkspacesIndex,
        load: () => call<Props>('workspaces_page'),
    },
    {
        pattern: '/workspaces/:id',
        page: WorkspaceShow,
        load: ({ id }) => call<Props>('workspace_page', { id }),
    },
    {
        pattern: '/projects/:id',
        page: ProjectShow,
        load: ({ id }) => call<Props>('project_page', { id }),
    },
    {
        pattern: '/projects/:projectId/items/create',
        page: ItemCreate,
        load: ({ projectId }) => call<Props>('item_create_page', { projectId }),
    },
    {
        pattern: '/projects/:projectId/items/:itemId/edit',
        page: ItemEdit,
        load: ({ projectId, itemId }) =>
            call<Props>('item_edit_page', { projectId, itemId }),
    },
    {
        pattern: '/materials',
        page: MaterialsIndex,
        load: () => call<Props>('materials_page'),
    },
    {
        pattern: '/reports',
        page: ReportsIndex,
        load: (_, query) =>
            call<Props>('reports_page', { filters: reportFiltersFrom(query) }),
    },
    {
        pattern: '/reports/compare',
        page: ReportsCompare,
        load: (_, query) => {
            const id = (key: string) => Number(query.get(key)) || null;

            return call<Props>('compare_page', {
                kind: query.get('kind'),
                a: id('a'),
                b: id('b'),
            });
        },
    },
    {
        pattern: '/users',
        page: UsersIndex,
        load: () => call<Props>('users_page'),
    },
    {
        pattern: '/settings',
        page: Settings,
        load: () => call<Props>('settings_page'),
    },
];
