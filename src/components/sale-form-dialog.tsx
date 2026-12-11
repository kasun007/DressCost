import { useState } from 'react';
import type { ReactNode } from 'react';
import ActionForm from '@/components/action-form';
import InputError from '@/components/input-error';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useMoney } from '@/hooks/use-money';
import { api } from '@/lib/api';
import { useCan } from '@/lib/auth';
import type { Input as Values } from '@/lib/api';
import { today } from '@/lib/dates';
import { SIZES } from '@/lib/sizes';
import type { SizeKey } from '@/lib/sizes';
import { cn } from '@/lib/utils';
import type { ItemDetail, Sale } from '@/types';

type Props = {
    item: ItemDetail;
    /** The sale to change; leave out to record a new one. */
    sale?: Sale;
    trigger: ReactNode;
};

/** Empty size boxes mean none sold in that size. */
function withZeros(values: Values): Values {
    const filled = { ...values };
    SIZES.forEach(({ key }) => {
        const field = `quantity_${key}`;
        if (String(filled[field] ?? '').trim() === '') {
            filled[field] = 0;
        }
    });

    return filled;
}

/**
 * Record how many pieces of an item were sold on a day, by size, with an
 * optional note (e.g. which shop). The day defaults to today.
 */
export default function SaleFormDialog({ item, sale, trigger }: Props) {
    const [open, setOpen] = useState(false);
    // What is typed in each size box, to show what will be left as you type.
    const startingValues = () =>
        Object.fromEntries(
            SIZES.map(({ key }) => [
                key,
                sale?.quantities[key] ? String(sale.quantities[key]) : '',
            ]),
        ) as Record<SizeKey, string>;
    const [typed, setTyped] = useState(startingValues);

    // Pieces left before this sale (a changed sale gives its own back).
    const before = (key: SizeKey) =>
        item.quantities[key] - item.sold[key] + (sale?.quantities[key] ?? 0);
    const selling = (key: SizeKey) => Math.max(0, Number(typed[key]) || 0);
    const after = (key: SizeKey) => before(key) - selling(key);
    // The sale's value at the item's selling price, for those who see prices.
    const money = useMoney();
    const showValue =
        useCan()('profit') && item.cost.selling_price !== undefined;
    const price = item.cost.selling_price ?? 0;
    const total = (count: (key: SizeKey) => number) =>
        SIZES.reduce((sum, { key }) => sum + count(key), 0);

    return (
        <Dialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    setTyped(startingValues());
                }
                setOpen(opening);
            }}
        >
            <DialogTrigger asChild>{trigger}</DialogTrigger>
            <DialogContent>
                <DialogTitle>
                    {sale ? 'Change sale' : `Record a sale of ${item.name}`}
                </DialogTitle>
                <DialogDescription>
                    How many pieces were sold in each size, and when. The Sales
                    report adds these up week by week.
                </DialogDescription>

                <ActionForm
                    action={(values) =>
                        api.sales.save(
                            item.id,
                            sale?.id ?? null,
                            withZeros(values),
                        )
                    }
                    success={sale ? 'Sale updated.' : 'Sale recorded.'}
                    onSuccess={() => setOpen(false)}
                    className="space-y-5"
                >
                    {({ processing, errors }) => (
                        <>
                            <div className="grid gap-2">
                                <Label htmlFor="sold_on">Sold on</Label>
                                <Input
                                    id="sold_on"
                                    name="sold_on"
                                    type="date"
                                    defaultValue={sale?.sold_on ?? today()}
                                    max={today()}
                                    className="w-44"
                                    required
                                />
                                <InputError message={errors.sold_on} />
                            </div>

                            <fieldset className="grid gap-2">
                                <legend className="mb-2 text-sm font-medium">
                                    Pieces sold
                                </legend>
                                <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                                    {SIZES.map((size) => {
                                        const left = after(size.key);

                                        return (
                                            <div
                                                key={size.key}
                                                className="grid gap-1.5"
                                            >
                                                <Label
                                                    htmlFor={`sale_${size.key}`}
                                                    className="text-xs"
                                                >
                                                    {size.label}
                                                </Label>
                                                <Input
                                                    id={`sale_${size.key}`}
                                                    name={`quantity_${size.key}`}
                                                    type="number"
                                                    min={0}
                                                    step={1}
                                                    inputMode="numeric"
                                                    placeholder="0"
                                                    value={typed[size.key]}
                                                    onChange={(event) =>
                                                        setTyped({
                                                            ...typed,
                                                            [size.key]:
                                                                event.target
                                                                    .value,
                                                        })
                                                    }
                                                    className="tabular-nums"
                                                />
                                                <span
                                                    className={cn(
                                                        'text-xs text-muted-foreground tabular-nums',
                                                        left < 0 &&
                                                            'font-medium text-warning',
                                                    )}
                                                >
                                                    {left < 0
                                                        ? `${-left} more than made`
                                                        : `${left} of ${before(size.key)} left`}
                                                </span>
                                                <InputError
                                                    message={
                                                        errors[
                                                            `quantity_${size.key}`
                                                        ]
                                                    }
                                                />
                                            </div>
                                        );
                                    })}
                                </div>
                                <InputError message={errors.quantity} />
                                <div className="mt-2 overflow-hidden rounded-xl border">
                                    <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 bg-positive-soft/60 px-4 py-3">
                                        <p className="text-sm font-medium">
                                            Total sold in this sale
                                        </p>
                                        <p className="text-right">
                                            <span className="text-2xl font-semibold tabular-nums">
                                                {total(selling)}
                                            </span>{' '}
                                            <span className="text-sm text-muted-foreground">
                                                {total(selling) === 1
                                                    ? 'piece'
                                                    : 'pieces'}
                                            </span>
                                            {showValue && (
                                                <span className="block text-sm font-medium tabular-nums">
                                                    {money(
                                                        price * total(selling),
                                                    )}
                                                    <span className="font-normal text-muted-foreground">
                                                        {' '}
                                                        ({total(selling)} ×{' '}
                                                        {money(price)})
                                                    </span>
                                                </span>
                                            )}
                                        </p>
                                    </div>
                                    <div className="grid grid-cols-3 divide-x text-center text-sm">
                                        <div className="p-2">
                                            <p className="text-xs text-muted-foreground">
                                                Left now
                                            </p>
                                            <p className="font-semibold tabular-nums">
                                                {total(before)}
                                            </p>
                                        </div>
                                        <div className="p-2">
                                            <p className="text-xs text-muted-foreground">
                                                This sale
                                            </p>
                                            <p className="font-semibold tabular-nums">
                                                − {total(selling)}
                                            </p>
                                        </div>
                                        <div className="p-2">
                                            <p className="text-xs text-muted-foreground">
                                                Left after
                                            </p>
                                            <p
                                                className={cn(
                                                    'font-semibold tabular-nums',
                                                    total(after) < 0 &&
                                                        'text-warning',
                                                )}
                                            >
                                                {total(after)}
                                            </p>
                                        </div>
                                    </div>
                                </div>
                            </fieldset>

                            <div className="grid gap-2">
                                <Label htmlFor="sale_note">
                                    Note{' '}
                                    <span className="font-normal text-muted-foreground">
                                        (optional, e.g. which shop)
                                    </span>
                                </Label>
                                <Input
                                    id="sale_note"
                                    name="note"
                                    maxLength={255}
                                    defaultValue={sale?.note ?? ''}
                                    placeholder="Shop 47, Galle Fort"
                                />
                                <InputError message={errors.note} />
                            </div>

                            <div className="flex justify-end">
                                <Button type="submit" disabled={processing}>
                                    {sale ? 'Save' : 'Record sale'}
                                </Button>
                            </div>
                        </>
                    )}
                </ActionForm>
            </DialogContent>
        </Dialog>
    );
}
