import '@fontsource-variable/hanken-grotesk';
import '@fontsource/tenor-sans';
import './app.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { routes } from '@/app-routes';
import { Toaster } from '@/components/ui/sonner';
import { TooltipProvider } from '@/components/ui/tooltip';
import { initializeTheme } from '@/hooks/use-appearance';
import AppLayout from '@/layouts/app-layout';
import { AuthGate } from '@/lib/auth';
import { AppRouter } from '@/lib/router';
import { listenForSyncedChanges } from '@/lib/sync-events';

initializeTheme();
listenForSyncedChanges();

createRoot(document.getElementById('app')!).render(
    <StrictMode>
        <TooltipProvider delayDuration={0}>
            <AuthGate>
                <AppRouter routes={routes} layout={AppLayout} />
            </AuthGate>
            <Toaster />
        </TooltipProvider>
    </StrictMode>,
);
