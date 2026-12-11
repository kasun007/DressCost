import { Trash2 } from 'lucide-react';
import { useState } from 'react';
import { runAction } from '@/components/action-form';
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

type Props = {
    /** Deletes the record. */
    action: () => Promise<unknown>;
    /** The toast shown once it is deleted. */
    success: string;
    /** Where to go afterwards; by default the current page reloads. */
    redirect?: string;
    title: string;
    description: string;
    label?: string;
};

/**
 * A delete button that asks for confirmation before submitting.
 */
export default function ConfirmDeleteButton({
    action,
    success,
    redirect,
    title,
    description,
    label,
}: Props) {
    const [open, setOpen] = useState(false);
    const [processing, setProcessing] = useState(false);

    const confirm = async () => {
        setProcessing(true);
        await runAction(action, {
            success,
            redirect: redirect ? () => redirect : undefined,
            onSuccess: () => setOpen(false),
        });
        setProcessing(false);
    };

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button
                    variant={label ? 'destructive' : 'ghost'}
                    size={label ? 'default' : 'icon'}
                    aria-label={label ?? 'Delete'}
                >
                    <Trash2 />
                    {label}
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogTitle>{title}</DialogTitle>
                <DialogDescription>{description}</DialogDescription>

                <DialogFooter className="gap-2">
                    <DialogClose asChild>
                        <Button variant="secondary">Cancel</Button>
                    </DialogClose>

                    <Button
                        variant="destructive"
                        disabled={processing}
                        onClick={confirm}
                    >
                        Delete
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}
