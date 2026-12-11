import { useState } from 'react';
import { runAction } from '@/components/action-form';
import type { FieldErrors } from '@/lib/api';

type SetData<T> = {
    <K extends keyof T>(key: K, value: T[K]): void;
    (data: T): void;
};

/**
 * Form state for forms that edit structured data (rows of materials and
 * costs), with field errors from the backend after `submit`.
 */
export function useForm<T extends object>(initial: T) {
    const [data, replaceData] = useState<T>(initial);
    const [errors, setErrors] = useState<FieldErrors>({});
    const [processing, setProcessing] = useState(false);

    const setData = ((key: keyof T | T, value?: unknown) => {
        if (typeof key === 'object') {
            replaceData(key);
        } else {
            replaceData((current) => ({ ...current, [key]: value }));
        }
    }) as SetData<T>;

    const submit = async <R,>(
        action: (data: T) => Promise<R>,
        options: Parameters<typeof runAction<R>>[1] = {},
    ) => {
        setProcessing(true);
        setErrors(await runAction(() => action(data), options));
        setProcessing(false);
    };

    return { data, setData, errors, processing, submit };
}
