import { ChevronsUpDown, KeyRound, LogOut } from 'lucide-react';
import { useState } from 'react';
import ChangePasswordDialog from '@/components/change-password-dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import {
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    useSidebar,
} from '@/components/ui/sidebar';
import { signOut, useUser } from '@/lib/auth';

/** The signed-in user at the foot of the sidebar: change password, sign out. */
export function NavUser() {
    const user = useUser();
    const { isMobile, state } = useSidebar();
    const [changing, setChanging] = useState(false);

    if (!user) {
        return null;
    }

    const role = user.is_super_admin ? 'Super admin' : 'User';

    return (
        <>
            <SidebarMenu className="px-2 pb-2">
                <SidebarMenuItem>
                    <DropdownMenu>
                        <DropdownMenuTrigger asChild>
                            <SidebarMenuButton
                                size="lg"
                                className="data-[state=open]:bg-sidebar-accent"
                                tooltip={{ children: user.username }}
                            >
                                <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-primary text-sm font-semibold text-primary-foreground uppercase">
                                    {user.username.slice(0, 1)}
                                </span>
                                <span className="grid flex-1 text-left text-sm leading-tight">
                                    <span className="truncate font-medium">
                                        {user.username}
                                    </span>
                                    <span className="truncate text-xs text-muted-foreground">
                                        {role}
                                    </span>
                                </span>
                                <ChevronsUpDown className="ml-auto size-4" />
                            </SidebarMenuButton>
                        </DropdownMenuTrigger>
                        <DropdownMenuContent
                            className="w-56"
                            side={
                                isMobile
                                    ? 'bottom'
                                    : state === 'collapsed'
                                      ? 'right'
                                      : 'top'
                            }
                            align="end"
                        >
                            <DropdownMenuLabel className="font-normal">
                                <p className="font-medium">{user.username}</p>
                                <p className="text-xs text-muted-foreground">
                                    {role}
                                </p>
                            </DropdownMenuLabel>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem onSelect={() => setChanging(true)}>
                                <KeyRound /> Change password
                            </DropdownMenuItem>
                            <DropdownMenuItem onSelect={() => void signOut()}>
                                <LogOut /> Sign out
                            </DropdownMenuItem>
                        </DropdownMenuContent>
                    </DropdownMenu>
                </SidebarMenuItem>
            </SidebarMenu>
            <ChangePasswordDialog open={changing} onOpenChange={setChanging} />
        </>
    );
}
