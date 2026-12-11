import { createContext, useContext, useEffect, useState } from 'react';
import type {
    AnchorHTMLAttributes,
    ComponentType,
    ReactNode,
    Ref,
} from 'react';
import { toast } from 'sonner';
import { ApiError, call } from '@/lib/api';
import type { BreadcrumbItem, User } from '@/types';

/**
 * A small hash router for the desktop app. Each route loads its page's props
 * from the Rust backend, so pages receive their data as props and never
 * fetch it themselves. `router.reload()` reloads the current page after a
 * change; `router.visit()` moves to another page.
 */

export type AppInfo = { name: string; currency: string; user: User | null };

type Layout = { breadcrumbs: BreadcrumbItem[] };

// Pages declare their props precisely; the router only passes them through.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
type AnyProps = any;

export type PageComponent = ComponentType<AnyProps> & {
    layout?: Layout | ((props: AnyProps) => Layout);
};

export type RouteDefinition = {
    /** e.g. "/projects/:projectId/items/:itemId/edit" */
    pattern: string;
    page: PageComponent;
    load: (
        params: Record<string, number>,
        query: URLSearchParams,
    ) => Promise<Record<string, unknown>>;
};

const HOME = '/dashboard';

let signedOut: () => void = () => {};

/** What to do when a page finds nobody signed in (set by the auth gate). */
export function onSignedOut(callback: () => void): void {
    signedOut = callback;
}

// Navigation ---------------------------------------------------------------

type Reason = 'navigate' | 'reload';
const listeners = new Set<(reason: Reason) => void>();
const emit = (reason: Reason) => listeners.forEach((listener) => listener(reason));

export const router = {
    /** Go to a page. With `replace`, the current history entry is replaced. */
    visit(url: string, { replace = false }: { replace?: boolean } = {}) {
        if (replace) {
            history.replaceState(null, '', `#${url}`);
            emit('navigate');
        } else {
            window.location.hash = url;
        }
    },
    /** Reload the current page's data, keeping its scroll position and state. */
    reload() {
        emit('reload');
    },
};

function currentUrl(): string {
    return window.location.hash.replace(/^#/, '') || HOME;
}

function resolve(routes: RouteDefinition[], path: string) {
    const parts = path.split('/').filter(Boolean);

    for (const route of routes) {
        const pattern = route.pattern.split('/').filter(Boolean);

        if (pattern.length !== parts.length) {
            continue;
        }

        const params: Record<string, number> = {};
        const matches = pattern.every((segment, index) => {
            if (!segment.startsWith(':')) {
                return segment === parts[index];
            }

            const value = Number(parts[index]);
            params[segment.slice(1)] = value;

            return Number.isInteger(value) && value > 0;
        });

        if (matches) {
            return { route, params };
        }
    }

    return null;
}

// Page context ---------------------------------------------------------------

type PageState = {
    url: string;
    props: Record<string, unknown> & AppInfo;
};

const PageContext = createContext<PageState | null>(null);

/** The current URL and props, including the app info every page can use. */
export function usePage(): PageState {
    const page = useContext(PageContext);

    if (!page) {
        throw new Error('usePage() must be used inside the router.');
    }

    return page;
}

type Loaded = {
    url: string;
    path: string;
    page: PageComponent;
    props: Record<string, unknown>;
    app: AppInfo;
};

export function AppRouter({
    routes,
    layout: AppLayout,
}: {
    routes: RouteDefinition[];
    layout: ComponentType<{ breadcrumbs: BreadcrumbItem[]; children: ReactNode }>;
}) {
    const [loaded, setLoaded] = useState<Loaded | null>(null);
    const [loading, setLoading] = useState(true);
    const [failure, setFailure] = useState<string | null>(null);

    useEffect(() => {
        let latest = 0;

        const load = async (reason: Reason) => {
            const ticket = ++latest;
            const url = currentUrl();
            const [path, search = ''] = url.split('?');
            const found = resolve(routes, path);

            if (!found) {
                router.visit(HOME, { replace: true });

                return;
            }

            setLoading(true);

            try {
                const [props, app] = await Promise.all([
                    found.route.load(found.params, new URLSearchParams(search)),
                    call<AppInfo>('app_info'),
                ]);

                if (ticket !== latest) {
                    return;
                }

                setLoaded({ url, path, page: found.route.page, props, app });
                setFailure(null);

                if (reason === 'navigate') {
                    window.scrollTo(0, 0);
                }
            } catch (error) {
                if (ticket !== latest) {
                    return;
                }

                const message =
                    error instanceof ApiError ? error.message : String(error);

                if (message === 'Please sign in.') {
                    signedOut();
                } else if (path !== HOME) {
                    // A deleted record, or a page the user may not open.
                    toast.error(
                        message === 'Not found.'
                            ? 'That page no longer exists.'
                            : message,
                    );
                    router.visit(HOME, { replace: true });
                } else {
                    setFailure(message);
                }
            } finally {
                if (ticket === latest) {
                    setLoading(false);
                }
            }
        };

        void load('navigate');
        const onHashChange = () => void load('navigate');
        const onEmit = (reason: Reason) => void load(reason);

        window.addEventListener('hashchange', onHashChange);
        listeners.add(onEmit);

        return () => {
            window.removeEventListener('hashchange', onHashChange);
            listeners.delete(onEmit);
        };
    }, [routes]);

    if (failure && !loaded) {
        return (
            <div className="flex min-h-svh items-center justify-center p-6">
                <div className="max-w-md rounded-2xl border bg-card p-6 text-sm shadow-soft">
                    <p className="font-semibold">DressCost couldn't open.</p>
                    <p className="mt-2 text-muted-foreground">{failure}</p>
                </div>
            </div>
        );
    }

    if (!loaded) {
        return null;
    }

    const { page: Page, props } = loaded;
    const layout =
        typeof Page.layout === 'function' ? Page.layout(props) : Page.layout;

    return (
        <PageContext.Provider
            value={{ url: loaded.url, props: { ...props, ...loaded.app } }}
        >
            {loading && (
                <div
                    aria-hidden
                    className="fixed inset-x-0 top-0 z-50 h-0.5 animate-pulse bg-brand"
                />
            )}
            <AppLayout breadcrumbs={layout?.breadcrumbs ?? []}>
                {/* A new path mounts a fresh page; a reload or query change keeps its state. */}
                <Page key={loaded.path} {...props} />
            </AppLayout>
        </PageContext.Provider>
    );
}

// Components -------------------------------------------------------------------

type LinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {
    /** A route path such as "/projects/3" (see `@/routes`). */
    href: string;
    /** Accepted for compatibility; every page loads locally and instantly. */
    prefetch?: boolean;
    ref?: Ref<HTMLAnchorElement>;
};

/** A link to another screen of the app. */
export function Link({ href, prefetch: _prefetch, ...props }: LinkProps) {
    return <a href={`#${href}`} {...props} />;
}

/** Sets the window title for the current page. */
export function Head({ title }: { title?: string }) {
    useEffect(() => {
        document.title = title ? `${title} - DressCost` : 'DressCost';
    }, [title]);

    return null;
}
