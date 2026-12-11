import {
    ChevronDown,
    Download,
    FileSpreadsheet,
    FileText,
    Printer,
    Send,
    Share,
} from 'lucide-react';
import { useRef, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { Anchor, Delivery, ExportFormat } from '@/lib/api';

const FORMATS: {
    format: ExportFormat;
    label: string;
    icon: typeof FileText;
}[] = [
    { format: 'pdf', label: 'PDF', icon: FileText },
    { format: 'xlsx', label: 'Excel', icon: FileSpreadsheet },
];

type Props = {
    /** Create the file and deliver it; resolves to where it was saved. */
    onExport: (
        format: ExportFormat,
        delivery: Delivery,
        anchor?: Anchor,
    ) => Promise<string>;
    label?: string;
};

/**
 * Export as a PDF or Excel file: send it with the Share menu (WhatsApp,
 * Mail, AirDrop…), save it, or open the PDF to print it. A copy is always
 * kept in Downloads/DressCost.
 */
export default function ExportMenu({ onExport, label = 'Export' }: Props) {
    const trigger = useRef<HTMLButtonElement>(null);
    const [busy, setBusy] = useState(false);

    const run = async (format: ExportFormat, delivery: Delivery) => {
        const rect = trigger.current?.getBoundingClientRect();
        setBusy(true);

        try {
            const path = await onExport(
                format,
                delivery,
                rect && {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                },
            );

            if (delivery === 'save') {
                toast.success('Saved to Downloads.', { description: path });
            } else if (delivery === 'open') {
                toast.success('Opened in Preview.', {
                    description: 'Press ⌘P there to print.',
                });
            }
        } catch (error) {
            toast.error(error instanceof Error ? error.message : String(error));
        } finally {
            setBusy(false);
        }
    };

    return (
        <DropdownMenu>
            <DropdownMenuTrigger asChild>
                <Button ref={trigger} variant="outline" disabled={busy}>
                    <Share /> {label} <ChevronDown className="opacity-60" />
                </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-64">
                {FORMATS.map(({ format, label, icon: Icon }, index) => (
                    <div key={format}>
                        {index > 0 && <DropdownMenuSeparator />}
                        <DropdownMenuLabel className="flex items-center gap-2 text-xs text-muted-foreground">
                            <Icon className="size-4" /> {label}
                        </DropdownMenuLabel>
                        <DropdownMenuItem
                            onSelect={() => void run(format, 'send')}
                        >
                            <Send />
                            <div>
                                <p>Send {label}…</p>
                                <p className="text-xs text-muted-foreground">
                                    WhatsApp, Mail, AirDrop and more
                                </p>
                            </div>
                        </DropdownMenuItem>
                        <DropdownMenuItem
                            onSelect={() => void run(format, 'save')}
                        >
                            <Download /> Save {label} to Downloads
                        </DropdownMenuItem>
                        {format === 'pdf' && (
                            <DropdownMenuItem
                                onSelect={() => void run(format, 'open')}
                            >
                                <Printer /> Print…
                            </DropdownMenuItem>
                        )}
                    </div>
                ))}
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
