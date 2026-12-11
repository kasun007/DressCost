import { call } from '@/lib/api';
import { refreshAuth } from '@/lib/auth';
import AuthCard from '@/pages/auth/auth-card';

/** First launch: create the super admin, who can then add other users. */
export default function SetupScreen() {
    return (
        <AuthCard
            title="Welcome to DressCost"
            description="Create the super admin account. The super admin can do everything, and adds other users and chooses what they may do."
            fields={[
                {
                    name: 'username',
                    label: 'Username',
                    autoComplete: 'username',
                    hint: 'Letters, numbers, dots, dashes or underscores.',
                },
                {
                    name: 'password',
                    label: 'Password',
                    type: 'password',
                    autoComplete: 'new-password',
                    hint: 'At least 8 characters.',
                },
                {
                    name: 'password_confirmation',
                    label: 'Confirm password',
                    type: 'password',
                    autoComplete: 'new-password',
                },
            ]}
            submitLabel="Create super admin"
            onSubmit={async (input) => {
                await call('setup_super_admin', { input });
                refreshAuth();
            }}
            footer="Keep this password safe: there is no way to recover it."
        />
    );
}
