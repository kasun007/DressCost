/**
 * URLs for every screen. The app uses hash routing (`#/projects/3`), so each
 * helper returns the path after the `#`; `Link` adds the `#`.
 */

type Query = Record<string, string | number | null | undefined>;

/** Append a query string, leaving out empty values. */
export function withQuery(path: string, query: Query = {}): string {
    const search = new URLSearchParams();

    for (const [key, value] of Object.entries(query)) {
        if (value !== null && value !== undefined && value !== '') {
            search.set(key, String(value));
        }
    }

    const text = search.toString();

    return text ? `${path}?${text}` : path;
}

export const dashboard = (): string => '/dashboard';

export const settings = (): string => '/settings';

export const users = (): string => '/users';
