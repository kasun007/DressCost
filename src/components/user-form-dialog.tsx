import { useState } from 'react';
import type { FormEvent, ReactNode } from 'react';
import InputError from '@/components/input-error';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useForm } from '@/hooks/use-form';
import { api } from '@/lib/api';
import type { Permission, PermissionInfo, User } from '@/types';

type Props = {
    permissions: PermissionInfo[];
    minPassword: number;
    user?: User;
    trigger: ReactNode;
};

type Data = {
    username: string;
    password: string;
    password_confirmation: string;
    active: boolean;
    permissions: Permission[];
};

/**
 * Add a user, or edit one: their username, whether they can sign in, what
 * they may do, and (optionally) a new password.
 */
export default function UserFormDialog({
    permissions,
    minPassword,
    user,
    trigger,
}: Props) {
    const [open, setOpen] = useState(false);

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>{trigger}</DialogTrigger>
            <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-lg">
                <DialogTitle>
                    {user ? `Edit ${user.username}` : 'Add user'}
                </DialogTitle>
                <DialogDescription>
                    {user?.is_super_admin
                        ? 'The super admin can always do everything.'
                        : 'Choose what this person may do. Everyone can view workspaces, projects, items and materials.'}
                </DialogDescription>
                {open && (
                    <UserForm
                        permissions={permissions}
                        minPassword={minPassword}
                        user={user}
                        onDone={() => setOpen(false)}
                    />
                )}
            </DialogContent>
        </Dialog>
    );
}

function UserForm({
    permissions,
    minPassword,
    user,
    onDone,
}: Omit<Props, 'trigger'> & { onDone: () => void }) {
    const { data, setData, submit, processing, errors } = useForm<Data>({
        username: user?.username ?? '',
        password: '',
        password_confirmation: '',
        active: user?.active ?? true,
        permissions: user?.is_super_admin
            ? []
            : (user?.permissions ?? ['reports']),
    });
    const isSuperAdmin = !!user?.is_super_admin;

    const toggle = (key: Permission, on: boolean) =>
        setData(
            'permissions',
            on
                ? [...data.permissions, key]
                : data.permissions.filter((p) => p !== key),
        );

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        void submit((values) => api.users.save(user?.id ?? null, values), {
            success: user ? 'User updated.' : 'User added.',
            onSuccess: onDone,
        });
    };

    return (
        <form onSubmit={handleSubmit} className="space-y-5">
            <div className="grid gap-2">
                <Label htmlFor="user-username">Username</Label>
                <Input
                    id="user-username"
                    value={data.username}
                    autoCapitalize="off"
                    spellCheck={false}
                    onChange={(e) => setData('username', e.target.value)}
                    required
                />
                <InputError message={errors.username} />
            </div>

            <div className="grid gap-4 sm:grid-cols-2">
                <div className="grid gap-2">
                    <Label htmlFor="user-password">
                        {user ? 'New password' : 'Password'}
                    </Label>
                    <Input
                        id="user-password"
                        type="password"
                        autoComplete="new-password"
                        value={data.password}
                        onChange={(e) => setData('password', e.target.value)}
                        required={!user}
                    />
                    <InputError message={errors.password} />
                </div>
                <div className="grid gap-2">
                    <Label htmlFor="user-password-confirmation">
                        Confirm password
                    </Label>
                    <Input
                        id="user-password-confirmation"
                        type="password"
                        autoComplete="new-password"
                        value={data.password_confirmation}
                        onChange={(e) =>
                            setData('password_confirmation', e.target.value)
                        }
                        required={!user || data.password !== ''}
                    />
                    <InputError message={errors.password_confirmation} />
                </div>
                <p className="-mt-2 text-xs text-muted-foreground sm:col-span-2">
                    At least {minPassword} characters.
                    {user && ' Leave empty to keep the current password.'}
                </p>
            </div>

            {!isSuperAdmin && (
                <>
                    <fieldset className="space-y-2">
                        <legend className="mb-2 text-sm font-medium">
                            Permissions
                        </legend>
                        {permissions.map((permission) => (
                            <label
                                key={permission.key}
                                className="flex cursor-pointer items-start gap-3 rounded-lg border p-3 transition-colors hover:bg-muted/50 has-checked:border-brand has-checked:bg-brand-soft/60"
                            >
                                <input
                                    type="checkbox"
                                    className="mt-0.5 size-4 accent-[var(--brand)]"
                                    checked={data.permissions.includes(
                                        permission.key,
                                    )}
                                    onChange={(e) =>
                                        toggle(permission.key, e.target.checked)
                                    }
                                />
                                <span>
                                    <span className="block text-sm font-medium">
                                        {permission.label}
                                    </span>
                                    <span className="block text-xs text-muted-foreground">
                                        {permission.description}
                                    </span>
                                </span>
                            </label>
                        ))}
                    </fieldset>

                    <label className="flex cursor-pointer items-center gap-3 text-sm">
                        <input
                            type="checkbox"
                            className="size-4 accent-[var(--brand)]"
                            checked={data.active}
                            onChange={(e) => setData('active', e.target.checked)}
                        />
                        Can sign in
                        <span className="text-xs text-muted-foreground">
                            (turn off to block this account without deleting
                            it)
                        </span>
                    </label>
                </>
            )}

            <DialogFooter className="gap-2">
                <DialogClose asChild>
                    <Button variant="secondary">Cancel</Button>
                </DialogClose>
                <Button type="submit" disabled={processing}>
                    {user ? 'Save changes' : 'Add user'}
                </Button>
            </DialogFooter>
        </form>
    );
}
