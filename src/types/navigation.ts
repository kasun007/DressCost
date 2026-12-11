import type { Permission } from './auth';
import type { LucideIcon } from 'lucide-react';

/** A route path such as "/projects/3" (see `@/routes`). */
export type Href = string;

export type BreadcrumbItem = {
    title: string;
    href: Href;
};

export type NavItem = {
    title: string;
    href: Href;
    icon?: LucideIcon | null;
    isActive?: boolean;
    /** Shown only to users with this permission, or only to the super admin. */
    requires?: Permission | 'super_admin';
};
