import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import SetupScreen from '@/pages/auth/setup';
import SignInScreen from '@/pages/auth/sign-in';
import { call } from '@/lib/api';
import { onSignedOut, usePage } from '@/lib/router';
import type { Permission, User } from '@/types';

type AuthState = { setup_required: boolean; user: User | null };

const listeners = new Set<() => void>();

/** Check again who is signed in, e.g. after signing in or out. */
export function refreshAuth(): void {
    listeners.forEach((listener) => listener());
}

onSignedOut(refreshAuth);

export async function signOut(): Promise<void> {
    await call('sign_out');
    history.replaceState(null, '', '#/dashboard');
    refreshAuth();
}

/**
 * Shows the app only to a signed-in user. On the first launch it asks for
 * the super admin's account; after that, for a username and password.
 */
export function AuthGate({ children }: { children: ReactNode }) {
    const [state, setState] = useState<AuthState | null>(null);
    const [failure, setFailure] = useState<string | null>(null);

    useEffect(() => {
        const load = () =>
            call<AuthState>('auth_state')
                .then(setState)
                .catch((error) => setFailure(String(error)));

        void load();
        listeners.add(load);

        return () => {
            listeners.delete(load);
        };
    }, []);

    if (failure) {
        return (
            <div className="flex min-h-svh items-center justify-center p-6 text-sm">
                DressCost couldn't open: {failure}
            </div>
        );
    }

    if (!state) {
        return null;
    }

    if (state.setup_required) {
        return <SetupScreen />;
    }

    if (!state.user) {
        return <SignInScreen />;
    }

    // A new key per user, so nothing of the previous user's pages is kept.
    return <div key={state.user.id}>{children}</div>;
}

/** The signed-in user. */
export function useUser(): User | null {
    return usePage().props.user;
}

/** Whether the signed-in user may do something. */
export function useCan(): (permission: Permission) => boolean {
    const user = useUser();

    return (permission) => !!user?.permissions.includes(permission);
}
