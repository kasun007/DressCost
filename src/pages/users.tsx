import { Pencil, ShieldCheck, UserPlus } from 'lucide-react';
import ConfirmDeleteButton from '@/components/confirm-delete-button';
import Heading from '@/components/heading';
import UserFormDialog from '@/components/user-form-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
    Table,
    TableBody,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { api } from '@/lib/api';
import { useUser } from '@/lib/auth';
import { formatDate } from '@/lib/dates';
import { Head } from '@/lib/router';
import { users as usersIndex } from '@/routes';
import type { PermissionInfo, User } from '@/types';

type Props = {
    users: User[];
    permissions: PermissionInfo[];
    min_password: number;
};

/** The super admin's list of users, with what each of them may do. */
export default function UsersIndex({ users, permissions, min_password }: Props) {
    const me = useUser();
    const labelOf = (key: string) =>
        permissions.find((p) => p.key === key)?.label ?? key;

    return (
        <>
            <Head title="Users" />

            <div className="space-y-6 p-4 md:p-6">
                <div className="flex flex-wrap items-start justify-between gap-4">
                    <Heading
                        title="Users"
                        description="Who can sign in to DressCost, and what each person may do."
                    />
                    <UserFormDialog
                        permissions={permissions}
                        minPassword={min_password}
                        trigger={
                            <Button>
                                <UserPlus /> Add user
                            </Button>
                        }
                    />
                </div>

                <div className="overflow-x-auto rounded-xl border bg-card">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead className="pl-4">User</TableHead>
                                <TableHead>Can do</TableHead>
                                <TableHead>Last signed in</TableHead>
                                <TableHead className="w-28 pr-4" />
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {users.map((user) => (
                                <TableRow
                                    key={user.id}
                                    className={
                                        user.active ? undefined : 'opacity-60'
                                    }
                                >
                                    <TableCell className="pl-4 align-top">
                                        <div className="flex items-center gap-2 font-medium">
                                            {user.username}
                                            {user.id === me?.id && (
                                                <span className="text-xs font-normal text-muted-foreground">
                                                    (you)
                                                </span>
                                            )}
                                        </div>
                                        <div className="mt-1">
                                            {user.is_super_admin ? (
                                                <Badge className="gap-1">
                                                    <ShieldCheck className="size-3" />
                                                    Super admin
                                                </Badge>
                                            ) : user.active ? (
                                                <Badge variant="secondary">
                                                    User
                                                </Badge>
                                            ) : (
                                                <Badge variant="outline">
                                                    Turned off
                                                </Badge>
                                            )}
                                        </div>
                                    </TableCell>
                                    <TableCell className="align-top whitespace-normal">
                                        {user.is_super_admin ? (
                                            <span className="text-sm text-muted-foreground">
                                                Everything, including users and
                                                settings
                                            </span>
                                        ) : user.permissions.length === 0 ? (
                                            <span className="text-sm text-muted-foreground">
                                                View only
                                            </span>
                                        ) : (
                                            <div className="flex flex-wrap gap-1.5">
                                                {user.permissions.map((key) => (
                                                    <Badge
                                                        key={key}
                                                        variant="outline"
                                                        className="font-normal"
                                                    >
                                                        {labelOf(key)}
                                                    </Badge>
                                                ))}
                                            </div>
                                        )}
                                    </TableCell>
                                    <TableCell className="align-top text-sm text-muted-foreground">
                                        {user.last_sign_in_at
                                            ? formatDate(
                                                  user.last_sign_in_at.slice(
                                                      0,
                                                      10,
                                                  ),
                                              )
                                            : 'Never'}
                                    </TableCell>
                                    <TableCell className="pr-4 align-top">
                                        <div className="flex justify-end gap-1">
                                            <UserFormDialog
                                                user={user}
                                                permissions={permissions}
                                                minPassword={min_password}
                                                trigger={
                                                    <Button
                                                        variant="ghost"
                                                        size="icon"
                                                        aria-label={`Edit ${user.username}`}
                                                    >
                                                        <Pencil />
                                                    </Button>
                                                }
                                            />
                                            {!user.is_super_admin && (
                                                <ConfirmDeleteButton
                                                    action={() =>
                                                        api.users.delete(
                                                            user.id,
                                                        )
                                                    }
                                                    success="User deleted."
                                                    title={`Delete ${user.username}?`}
                                                    description="They won't be able to sign in any more. Their work stays in DressCost."
                                                />
                                            )}
                                        </div>
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            </div>
        </>
    );
}

UsersIndex.layout = {
    breadcrumbs: [{ title: 'Users', href: usersIndex() }],
};
