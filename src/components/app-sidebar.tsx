import { Link } from '@/lib/router';
import AppLogo from '@/components/app-logo';
import { NavMain } from '@/components/nav-main';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarHeader,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
} from '@/components/ui/sidebar';
import { NavUser } from '@/components/nav-user';
import {
    mainNavItems,
    settingsNavItems,
    useNavItems,
} from '@/lib/navigation';
import { dashboard } from '@/routes';

export function AppSidebar() {
    const main = useNavItems(mainNavItems);
    const footer = useNavItems(settingsNavItems);

    return (
        <Sidebar collapsible="icon" variant="sidebar">
            <SidebarHeader>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton size="lg" asChild>
                            <Link href={dashboard()} prefetch>
                                <AppLogo />
                            </Link>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
            </SidebarHeader>

            <SidebarContent>
                <NavMain items={main} />
            </SidebarContent>

            <SidebarFooter>
                {footer.length > 0 && <NavMain items={footer} />}
                <NavUser />
            </SidebarFooter>
        </Sidebar>
    );
}
