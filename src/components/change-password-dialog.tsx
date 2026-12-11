import type { FormEvent } from 'react';
import InputError from '@/components/input-error';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useForm } from '@/hooks/use-form';
import { api } from '@/lib/api';

type Props = { open: boolean; onOpenChange: (open: boolean) => void };

/** Change your own password; the current one is needed. */
export default function ChangePasswordDialog({ open, onOpenChange }: Props) {
    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent>
                <DialogTitle>Change password</DialogTitle>
                <DialogDescription>
                    Use at least 8 characters.
                </DialogDescription>
                {open && <PasswordForm onDone={() => onOpenChange(false)} />}
            </DialogContent>
        </Dialog>
    );
}

function PasswordForm({ onDone }: { onDone: () => void }) {
    const { data, setData, submit, processing, errors } = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });

    const fields = [
        ['current_password', 'Current password', 'current-password'],
        ['password', 'New password', 'new-password'],
        ['password_confirmation', 'Confirm new password', 'new-password'],
    ] as const;

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        void submit((values) => api.account.changePassword(values), {
            success: 'Password changed.',
            onSuccess: onDone,
        });
    };

    return (
        <form onSubmit={handleSubmit} className="space-y-4">
            {fields.map(([name, label, autoComplete]) => (
                <div key={name} className="grid gap-2">
                    <Label htmlFor={`account-${name}`}>{label}</Label>
                    <Input
                        id={`account-${name}`}
                        type="password"
                        autoComplete={autoComplete}
                        value={data[name]}
                        onChange={(e) => setData(name, e.target.value)}
                        required
                    />
                    <InputError message={errors[name]} />
                </div>
            ))}
            <DialogFooter className="gap-2">
                <DialogClose asChild>
                    <Button variant="secondary">Cancel</Button>
                </DialogClose>
                <Button type="submit" disabled={processing}>
                    Change password
                </Button>
            </DialogFooter>
        </form>
    );
}
