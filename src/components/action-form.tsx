import { useState } from 'react';
import type { FormEvent, FormHTMLAttributes, ReactNode } from 'react';
import { toast } from 'sonner';
import { ApiError } from '@/lib/api';
import type { FieldErrors, Input } from '@/lib/api';
import { router } from '@/lib/router';

type State = { processing: boolean; errors: FieldErrors };

type Props<T> = Omit<
    FormHTMLAttributes<HTMLFormElement>,
    'action' | 'children' | 'onSubmit'
> & {
    /** Save the form's values; field errors are shown next to their inputs. */
    action: (values: Input) => Promise<T>;
    /** A toast to show when the action succeeds. */
    success?: string;
    /** The page to go to afterwards; by default the current page reloads. */
    redirect?: (result: T) => string;
    onSuccess?: (result: T) => void;
    children: (state: State) => ReactNode;
};

/** Run an action with a form's values, like submitting a form to a server. */
export async function runAction<T>(
    action: () => Promise<T>,
    {
        success,
        redirect,
        onSuccess,
    }: Pick<Props<T>, 'success' | 'redirect' | 'onSuccess'> = {},
): Promise<FieldErrors> {
    try {
        const result = await action();

        if (success) {
            toast.success(success);
        }

        onSuccess?.(result);

        if (redirect) {
            router.visit(redirect(result));
        } else {
            router.reload();
        }

        return {};
    } catch (error) {
        if (error instanceof ApiError && error.isValidation) {
            return error.errors;
        }

        toast.error(error instanceof Error ? error.message : String(error));

        return {};
    }
}

/**
 * A form whose named inputs are passed to `action` when submitted. Inputs
 * keep their own values (use `defaultValue`), as with a plain HTML form.
 */
export default function ActionForm<T>({
    action,
    success,
    redirect,
    onSuccess,
    children,
    ...props
}: Props<T>) {
    const [state, setState] = useState<State>({
        processing: false,
        errors: {},
    });

    const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const values = Object.fromEntries(new FormData(event.currentTarget));

        setState({ processing: true, errors: state.errors });
        const errors = await runAction(() => action(values), {
            success,
            redirect,
            onSuccess,
        });
        setState({ processing: false, errors });
    };

    return (
        <form {...props} onSubmit={handleSubmit}>
            {children(state)}
        </form>
    );
}
