import { Link } from '@/lib/router';
import { Menu } from 'lucide-react';
import { useSidebar } from '@/components/ui/sidebar';
import { useCurrentUrl } from '@/hooks/use-current-url';
import { mainNavItems, useNavItems } from '@/lib/navigation';
import { cn } from '@/lib/utils';

/**
 * Phone navigation: a floating glass-strong tab bar at the bottom of the screen,
 * clear of the home indicator. "More" opens the full menu (settings, log out).
 */
export function MobileBottomNav() {
    const { isCurrentOrParentUrl } = useCurrentUrl();
    const { setOpenMobile } = useSidebar();
    const items = useNavItems(mainNavItems);

    const tab =
        'flex min-h-14 flex-1 flex-col items-center justify-center gap-1 rounded-xl text-[11px] font-medium transition-colors duration-150 active:scale-95 motion-reduce:active:scale-100';

    return (
        <nav
            aria-label="Main"
            className="fixed inset-x-3 bottom-[max(0.75rem,env(safe-area-inset-bottom))] z-30 flex gap-1 rounded-2xl border glass-strong p-1.5 shadow-lift md:hidden"
        >
            {items.map((item) => {
                const active = isCurrentOrParentUrl(item.href);

                return (
                    <Link
                        key={item.title}
                        href={item.href}
                        prefetch
                        aria-current={active ? 'page' : undefined}
                        className={cn(
                            tab,
                            active
                                ? 'bg-brand-soft text-brand-text'
                                : 'text-muted-foreground hover:text-foreground',
                        )}
                    >
                        {item.icon && (
                            <item.icon
                                className="size-5"
                                strokeWidth={active ? 2.25 : 1.75}
                                aria-hidden
                            />
                        )}
                        {item.title}
                    </Link>
                );
            })}
            <button
                type="button"
                onClick={() => setOpenMobile(true)}
                className={cn(
                    tab,
                    'text-muted-foreground hover:text-foreground',
                )}
            >
                <Menu className="size-5" strokeWidth={1.75} aria-hidden />
                More
            </button>
        </nav>
    );
}
