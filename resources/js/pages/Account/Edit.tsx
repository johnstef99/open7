import { Form } from '@inertiajs/react';

import Layout from '../../components/Layout';
import LegalLinks from '../../components/LegalLinks';
import Notifications from '../../components/Notifications';

export default function Edit({ account }: { account: { name: string; email: string | null } }) {
    const { email } = account;
    if (email === null) {
        return <GuestAccount name={account.name} />;
    }

    return (
        <Layout title="Account">
            <section className="panel auth-panel account-settings">
                <h2>Account</h2>

                <Form action="/account" method="put" options={{ preserveScroll: true }}>
                    {({ errors, processing }) => (
                        <>
                            <h3>Your details</h3>
                            <label className="field">
                                Display name
                                <input
                                    name="name"
                                    autoComplete="nickname"
                                    maxLength={24}
                                    defaultValue={account.name}
                                    required
                                />
                            </label>
                            {errors.name && <p className="error">{errors.name}</p>}
                            <label className="field">
                                Email
                                <input type="email" name="email" autoComplete="email" defaultValue={email} required />
                            </label>
                            {errors.email && <p className="error">{errors.email}</p>}
                            <small className="muted">Changing your email asks you to verify the new one.</small>
                            <button className="primary" type="submit" disabled={processing}>
                                Save details
                            </button>
                        </>
                    )}
                </Form>

                <Form
                    action="/account/password"
                    method="put"
                    options={{ preserveScroll: true }}
                    resetOnSuccess
                    resetOnError
                >
                    {({ errors, processing }) => (
                        <>
                            <h3>Password</h3>
                            <label className="field">
                                Current password
                                <input
                                    type="password"
                                    name="current_password"
                                    autoComplete="current-password"
                                    required
                                />
                            </label>
                            {errors.current_password && <p className="error">{errors.current_password}</p>}
                            <label className="field">
                                New password
                                <input type="password" name="password" autoComplete="new-password" required />
                            </label>
                            {errors.password && <p className="error">{errors.password}</p>}
                            <label className="field">
                                Confirm new password
                                <input
                                    type="password"
                                    name="password_confirmation"
                                    autoComplete="new-password"
                                    required
                                />
                            </label>
                            <button type="submit" disabled={processing}>
                                Change password
                            </button>
                        </>
                    )}
                </Form>

                <Notifications />

                <Form
                    action="/account"
                    method="delete"
                    resetOnError
                    onBefore={() => confirm('Delete your account for good? Your games and friends will be removed.')}
                >
                    {({ errors, processing }) => (
                        <div className="danger-zone">
                            <h3>Delete account</h3>
                            <p className="muted">
                                This removes your profile, friends and game history. It can’t be undone.
                            </p>
                            <label className="field">
                                Password
                                <input type="password" name="password" autoComplete="current-password" required />
                            </label>
                            {errors.password && <p className="error">{errors.password}</p>}
                            <button className="danger" type="submit" disabled={processing}>
                                Delete my account
                            </button>
                        </div>
                    )}
                </Form>
                <LegalLinks />
            </section>
        </Layout>
    );
}

function GuestAccount({ name }: { name: string }) {
    return (
        <Layout title="Account">
            <section className="panel auth-panel account-settings">
                <h2>Guest account</h2>
                <p className="muted">
                    You’re playing as <strong>{name}</strong>. Add an email and password to keep your games and friends
                    and sign in from other devices. Logging out deletes a guest account.
                </p>

                <Form action="/account/registration" method="post" resetOnError={['password', 'password_confirmation']}>
                    {({ errors, processing }) => (
                        <>
                            <h3>Save your account</h3>
                            <label className="field">
                                Email
                                <input type="email" name="email" autoComplete="email" required />
                            </label>
                            {errors.email && <p className="error">{errors.email}</p>}
                            <label className="field">
                                Password
                                <input type="password" name="password" autoComplete="new-password" required />
                            </label>
                            {errors.password && <p className="error">{errors.password}</p>}
                            <label className="field">
                                Confirm password
                                <input
                                    type="password"
                                    name="password_confirmation"
                                    autoComplete="new-password"
                                    required
                                />
                            </label>
                            <button className="primary" type="submit" disabled={processing}>
                                Save account
                            </button>
                        </>
                    )}
                </Form>

                <Notifications />
                <LegalLinks />
            </section>
        </Layout>
    );
}
