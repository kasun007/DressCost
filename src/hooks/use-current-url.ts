import { usePage } from '@/lib/router';
import type { Href } from '@/types';

export type UseCurrentUrlReturn = {
    /** The current route path, without its query string. */
    currentUrl: string;
    isCurrentUrl: (url: Href) => boolean;
    /** True for the page itself or any page below it, e.g. a workspace's projects. */
    isCurrentOrParentUrl: (url: Href) => boolean;
};

const pathOf = (url: Href) => url.split('?')[0];

export function useCurrentUrl(): UseCurrentUrlReturn {
    const currentUrl = pathOf(usePage().url);

    return {
        currentUrl,
        isCurrentUrl: (url) => pathOf(url) === currentUrl,
        isCurrentOrParentUrl: (url) => currentUrl.startsWith(pathOf(url)),
    };
}
