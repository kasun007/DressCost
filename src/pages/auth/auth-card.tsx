import { useEffect, useState } from 'react';
import type { FormEvent, ReactNode } from 'react';
import AppLogoIcon from '@/components/app-logo-icon';
import InputError from '@/components/input-error';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Spinner } from '@/components/ui/spinner';
import { ApiError } from '@/lib/api';
import type { FieldErrors } from '@/lib/api';

export type Field = {
    name: string;
    label: string;
    type?: 'text' | 'password';
    autoComplete?: string;
    hint?: string;
};

type Props = {
    title: string;
    description: string;
    fields: Field[];
    submitLabel: string;
    /** Sends the values; throws an ApiError with field errors on failure. */
    onSubmit: (values: Record<string, string>) => Promise<void>;
    footer?: ReactNode;
};

/**
 * A centred card with the DressCost mark and a small form, used before
 * anyone is signed in (first-launch setup and sign-in).
 */
export default function AuthCard({
    title,
    description,
    fields,
    submitLabel,
    onSubmit,
    footer,
}: Props) {
    const [values, setValues] = useState<Record<string, string>>(() =>
        Object.fromEntries(fields.map((f) => [f.name, ''])),
    );
    const [errors, setErrors] = useState<FieldErrors>({});
    const [message, setMessage] = useState<string | null>(null);
    const [processing, setProcessing] = useState(false);

    useEffect(() => {
        document.title = `${title} - DressCost`;
    }, [title]);

    const submit = async (event: FormEvent) => {
        event.preventDefault();
        setProcessing(true);
        setErrors({});
        setMessage(null);

        try {
            await onSubmit(values);
        } catch (error) {
            if (error instanceof ApiError && error.isValidation) {
                setErrors(error.errors);
            } else {
                setMessage(
                    error instanceof Error ? error.message : String(error),
                );
            }
        } finally {
            setProcessing(false);
        }
    };

    return (
        <div className="flex min-h-svh items-center justify-center bg-gradient-to-br from-background via-background to-brand-soft p-6">
            <div className="w-full max-w-sm space-y-6">
                <div className="flex flex-col items-center gap-3 text-center">
                    <div className="flex size-12 items-center justify-center rounded-2xl bg-primary text-primary-foreground shadow-lift">
                        <AppLogoIcon className="size-6 fill-current" />
                    </div>
                    <div>
                        <h1 className="text-xl font-semibold tracking-tight">
                            {title}
                        </h1>
                        <p className="mt-1 text-sm text-muted-foreground">
                            {description}
                        </p>
                    </div>
                </div>

                <form
                    onSubmit={submit}
                    className="space-y-4 rounded-2xl border bg-card p-6 shadow-soft"
                >
                    {fields.map((field, index) => (
                        <div key={field.name} className="grid gap-2">
                            <Label htmlFor={field.name}>{field.label}</Label>
                            <Input
                                id={field.name}
                                type={field.type ?? 'text'}
                                autoComplete={field.autoComplete}
                                autoFocus={index === 0}
                                autoCapitalize="off"
                                spellCheck={false}
                                value={values[field.name]}
                                onChange={(e) =>
                                    setValues({
                                        ...values,
                                        [field.name]: e.target.value,
                                    })
                                }
                                required
                            />
                            {field.hint && !errors[field.name] && (
                                <p className="text-xs text-muted-foreground">
                                    {field.hint}
                                </p>
                            )}
                            <InputError message={errors[field.name]} />
                        </div>
                    ))}

                    {message && <InputError message={message} />}

                    <Button
                        type="submit"
                        className="w-full"
                        disabled={processing}
                    >
                        {processing && <Spinner />}
                        {submitLabel}
                    </Button>
                </form>

                {footer && (
                    <div className="text-center text-xs text-muted-foreground">
                        {footer}
                    </div>
                )}
            </div>
        </div>
    );
}
