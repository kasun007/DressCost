import { withQuery } from '@/routes';

type Query = Record<string, string | number | null | undefined>;

export const index = (query?: Query): string => withQuery('/reports', query);

export const compare = (query?: Query): string =>
    withQuery('/reports/compare', query);
