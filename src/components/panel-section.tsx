import { ChevronDown } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import {
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger,
} from '@/components/ui/collapsible';
import { tint, TONES } from '@/lib/tones';
import type { Tone } from '@/lib/tones';
import { cn } from '@/lib/utils';

type Props = {
    title: ReactNode;
    icon: LucideIcon;
    /** The section's colour, e.g. materials are blue and sales green. */
    tone: Tone;
    /** Its key figure, shown in the header even when it is closed. */
    summary?: ReactNode;
    /** Shown on the right of the header, e.g. a button (not part of the toggle). */
    action?: ReactNode;
    /** Whether it starts open. */
    defaultOpen?: boolean;
    className?: string;
    children: ReactNode;
};

/**
 * A collapsible section of an item's breakdown. The header (a stripe on
 * top, a soft tint and an icon chip in the section's colour, the title and
 * its key figure) opens and closes it; the title and figure stay in the text
 * colour.
 */
export default function PanelSection({
    title,
    icon: Icon,
    tone,
    summary,
    action,
    defaultOpen = false,
    className,
    children,
}: Props) {
    const color = TONES[tone];

    return (
        <Collapsible
            defaultOpen={defaultOpen}
            className={cn(
                'group/panel overflow-hidden rounded-lg border bg-background/60',
                className,
            )}
        >
            <div
                className="flex items-center gap-2 pr-2"
                style={{
                    borderTop: `3px solid ${color}`,
                    backgroundColor: tint(color, 7),
                }}
            >
                <CollapsibleTrigger className="flex min-w-0 flex-1 items-center gap-2.5 px-4 py-2.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring">
                    <span
                        aria-hidden
                        className="flex size-7 shrink-0 items-center justify-center rounded-md"
                        style={{ backgroundColor: tint(color, 18), color }}
                    >
                        <Icon className="size-4" />
                    </span>
                    <h4 className="min-w-0 flex-1 text-sm font-semibold">
                        {title}
                    </h4>
                    {summary && (
                        <span className="shrink-0 text-sm font-semibold whitespace-nowrap tabular-nums">
                            {summary}
                        </span>
                    )}
                    <ChevronDown className="size-4 shrink-0 text-muted-foreground transition-transform duration-200 group-data-[state=open]/panel:rotate-180" />
                </CollapsibleTrigger>
                {action && <div className="shrink-0">{action}</div>}
            </div>
            <CollapsibleContent className="border-t">
                {children}
            </CollapsibleContent>
        </Collapsible>
    );
}
