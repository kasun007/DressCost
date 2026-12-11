import {
    Briefcase,
    ChartColumn,
    LayoutGrid,
    Scissors,
    Settings,
    Users,
} from 'lucide-react';
import { useUser } from '@/lib/auth';
import { dashboard, settings, users } from '@/routes';
import { index as materialsIndex } from '@/routes/materials';
import { index as reportsIndex } from '@/routes/reports';
import { index as workspacesIndex } from '@/routes/workspaces';
import type { NavItem } from '@/types';

/**
 * The app's main navigation, shared by the sidebar and header layouts.
 */
export const mainNavItems: NavItem[] = [
    {
        title: 'Dashboard',
        href: dashboard(),
        icon: LayoutGrid,
    },
    {
        title: 'Workspaces',
        href: workspacesIndex(),
        icon: Briefcase,
    },
    {
        title: 'Materials',
        href: materialsIndex(),
        icon: Scissors,
    },
    {
        title: 'Reports',
        href: reportsIndex(),
        icon: ChartColumn,
        requires: 'reports',
    },
];

/** Shown at the foot of the sidebar (and in "More" on small windows). */
export const settingsNavItems: NavItem[] = [
    {
        title: 'Users',
        href: users(),
        icon: Users,
        requires: 'super_admin',
    },
    {
        title: 'Settings',
        href: settings(),
        icon: Settings,
        requires: 'super_admin',
    },
];

/** The items the signed-in user may open. */
export function useNavItems(items: NavItem[]): NavItem[] {
    const user = useUser();

    return items.filter(
        ({ requires }) =>
            !requires ||
            (requires === 'super_admin'
                ? !!user?.is_super_admin
                : !!user?.permissions.includes(requires)),
    );
}
