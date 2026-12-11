import { call } from '@/lib/api';
import { refreshAuth } from '@/lib/auth';
import AuthCard from '@/pages/auth/auth-card';

/** Sign in with a username and password. */
export default function SignInScreen() {
    return (
        <AuthCard
            title="Sign in to DressCost"
            description="Enter your username and password."
            fields={[
                {
                    name: 'username',
                    label: 'Username',
                    autoComplete: 'username',
                },
                {
                    name: 'password',
                    label: 'Password',
                    type: 'password',
                    autoComplete: 'current-password',
                },
            ]}
            submitLabel="Sign in"
            onSubmit={async (input) => {
                await call('sign_in', { input });
                refreshAuth();
            }}
            footer="Forgot your password? Ask the super admin to set a new one."
        />
    );
}
