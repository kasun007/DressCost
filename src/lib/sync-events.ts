import { listen } from '@tauri-apps/api/event';
import { toast } from 'sonner';
import { router } from '@/lib/router';

/**
 * When changes arrive from another Mac, reload the page on screen so it
 * shows them. Forms keep what is being typed (a reload keeps page state).
 */
export function listenForSyncedChanges(): void {
    void listen<{ from: string }>('sync://changed', (event) => {
        router.reload();
        toast(`Updated from ${event.payload.from}`, { duration: 2500 });
    });
}
