import { Minus, Plus } from 'lucide-react';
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
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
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

/** How the pieces are entered: one total, or a count per size. */
type Mode = 'total' | 'sizes';

/** A sale has sizes when any of its pieces were given one. */
const hasSizes = (sale?: Sale) =>
    sale !== undefined && SIZES.some(({ key }) => sale.quantities[key] > 0);

/**
 * The values to send: a total goes as pieces without a size (and no
 * sizes); sizes go with no total. Empty size boxes mean none sold.
 */
function toSend(values: Values, mode: Mode, total: string): Values {
    const sent = { ...values };
    SIZES.forEach(({ key }) => {
        const field = `quantity_${key}`;
        if (mode === 'total' || String(sent[field] ?? '').trim() === '') {
            sent[field] = 0;
        }
    });
    sent.quantity_unsized = mode === 'total' ? total : 0;

    return sent;
}

/**
 * Record how many pieces of an item were sold on a day, with an optional
 * note (e.g. which shop). The pieces are a single total by default; "By
 * size" splits them into sizes. The day defaults to today.
 */
export default function SaleFormDialog({ item, sale, trigger }: Props) {
    const [open, setOpen] = useState(false);
    const startingMode = (): Mode => (hasSizes(sale) ? 'sizes' : 'total');
    const [mode, setMode] = useState<Mode>(startingMode);
    // What is typed, to show what will be left as you type.
    const startingSizes = () =>
        Object.fromEntries(
            SIZES.map(({ key }) => [
                key,
                sale?.quantities[key] ? String(sale.quantities[key]) : '',
            ]),
        ) as Record<SizeKey, string>;
    const [typed, setTyped] = useState(startingSizes);
    const startingTotal = () =>
        sale && !hasSizes(sale) ? String(sale.pieces) : '';
    const [typedTotal, setTypedTotal] = useState(startingTotal);

    // Pieces left of a size before this sale (a changed sale gives its own
    // back). Pieces sold without a size can't be taken off any one size.
    const before = (key: SizeKey) =>
        item.quantities[key] - item.sold[key] + (sale?.quantities[key] ?? 0);
    const selling = (key: SizeKey) => Math.max(0, Number(typed[key]) || 0);
    const after = (key: SizeKey) => before(key) - selling(key);

    const count = (text: string) => Math.max(0, Math.floor(Number(text) || 0));
    const thisSale =
        mode === 'total'
            ? count(typedTotal)
            : SIZES.reduce((sum, { key }) => sum + selling(key), 0);
    const leftNow = item.quantity - item.sold_total + (sale?.pieces ?? 0);
    const leftAfter = leftNow - thisSale;

    // The sale's value at the item's selling price, for those who see prices.
    const money = useMoney();
    const showValue =
        useCan()('profit') && item.cost.selling_price !== undefined;
    const price = item.cost.selling_price ?? 0;

    const step = (by: number) =>
        setTypedTotal(String(Math.max(0, count(typedTotal) + by)));

    return (
        <Dialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    setMode(startingMode());
                    setTyped(startingSizes());
                    setTypedTotal(startingTotal());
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
                    How many pieces were sold, and when. The Sales report adds
                    these up week by week.
                </DialogDescription>

                <ActionForm
                    action={(values) =>
                        api.sales.save(
                            item.id,
                            sale?.id ?? null,
                            toSend(values, mode, typedTotal),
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

                            <fieldset
                                className="grid gap-3"
                                aria-labelledby="sale_pieces"
                            >
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <p
                                        id="sale_pieces"
                                        className="text-sm font-medium"
                                    >
                                        Pieces sold
                                    </p>
                                    <ToggleGroup
                                        type="single"
                                        variant="outline"
                                        size="sm"
                                        value={mode}
                                        onValueChange={(value) =>
                                            value && setMode(value as Mode)
                                        }
                                        aria-label="How to enter the pieces"
                                    >
                                        <ToggleGroupItem
                                            value="total"
                                            className="px-3"
                                        >
                                            Total
                                        </ToggleGroupItem>
                                        <ToggleGroupItem
                                            value="sizes"
                                            className="px-3"
                                        >
                                            By size
                                        </ToggleGroupItem>
                                    </ToggleGroup>
                                </div>

                                {mode === 'total' ? (
                                    <div className="grid gap-1.5">
                                        <Label
                                            htmlFor="sale_total"
                                            className="sr-only"
                                        >
                                            How many pieces were sold
                                        </Label>
                                        <div className="flex items-center gap-2">
                                            <Button
                                                type="button"
                                                variant="outline"
                                                size="icon"
                                                className="size-12"
                                                onClick={() => step(-1)}
                                                disabled={
                                                    count(typedTotal) === 0
                                                }
                                                aria-label="One fewer"
                                            >
                                                <Minus />
                                            </Button>
                                            <Input
                                                id="sale_total"
                                                type="number"
                                                min={1}
                                                step={1}
                                                inputMode="numeric"
                                                placeholder="0"
                                                autoFocus
                                                value={typedTotal}
                                                onChange={(event) =>
                                                    setTypedTotal(
                                                        event.target.value,
                                                    )
                                                }
                                                className="h-12 w-28 text-center text-2xl font-semibold tabular-nums md:text-2xl"
                                            />
                                            <Button
                                                type="button"
                                                variant="outline"
                                                size="icon"
                                                className="size-12"
                                                onClick={() => step(1)}
                                                aria-label="One more"
                                            >
                                                <Plus />
                                            </Button>
                                            <span className="text-sm text-muted-foreground">
                                                of {leftNow} left
                                            </span>
                                        </div>
                                        <p className="text-xs text-muted-foreground">
                                            No need to say which sizes. Choose
                                            By size if you want to track them.
                                        </p>
                                        <InputError
                                            message={errors.quantity_unsized}
                                        />
                                    </div>
                                ) : (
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
                                        {item.sold_no_size > 0 && (
                                            <p className="col-span-full text-xs text-muted-foreground">
                                                {item.sold_no_size}{' '}
                                                {item.sold_no_size === 1
                                                    ? 'piece was'
                                                    : 'pieces were'}{' '}
                                                sold without a size, so they
                                                aren&apos;t taken off any size
                                                here.
                                            </p>
                                        )}
                                    </div>
                                )}
                                <InputError message={errors.quantity} />

                                <div className="overflow-hidden rounded-xl border">
                                    <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 bg-positive-soft/60 px-4 py-3">
                                        <p className="text-sm font-medium">
                                            Total sold in this sale
                                        </p>
                                        <p className="text-right">
                                            <span className="text-2xl font-semibold tabular-nums">
                                                {thisSale}
                                            </span>{' '}
                                            <span className="text-sm text-muted-foreground">
                                                {thisSale === 1
                                                    ? 'piece'
                                                    : 'pieces'}
                                            </span>
                                            {showValue && (
                                                <span className="block text-sm font-medium tabular-nums">
                                                    {money(price * thisSale)}
                                                    <span className="font-normal text-muted-foreground">
                                                        {' '}
                                                        ({thisSale} ×{' '}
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
                                                {leftNow}
                                            </p>
                                        </div>
                                        <div className="p-2">
                                            <p className="text-xs text-muted-foreground">
                                                This sale
                                            </p>
                                            <p className="font-semibold tabular-nums">
                                                − {thisSale}
                                            </p>
                                        </div>
                                        <div className="p-2">
                                            <p className="text-xs text-muted-foreground">
                                                Left after
                                            </p>
                                            <p
                                                className={cn(
                                                    'font-semibold tabular-nums',
                                                    leftAfter < 0 &&
                                                        'text-warning',
                                                )}
                                            >
                                                {leftAfter}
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
