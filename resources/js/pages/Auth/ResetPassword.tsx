import { Form, Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

export default function ResetPassword({ token, email }: { token: string; email: string }) {
    return (
        <Layout title="Choose a new password">
            <section className="panel auth-panel">
                <h2>Choose a new password</h2>
                <Form action="/reset-password" method="post" resetOnError={['password', 'password_confirmation']}>
                    {({ errors, processing }) => (
                        <>
                            <input type="hidden" name="token" value={token} />
                            <label className="field">
                                Email
                                <input
                                    type="email"
                                    name="email"
                                    autoComplete="username"
                                    defaultValue={email}
                                    readOnly
                                />
                            </label>
                            {errors.email && (
                                <p className="error">
                                    {errors.email} <Link href="/forgot-password">Get a new link</Link>
                                </p>
                            )}
                            <label className="field">
                                New password
                                <input type="password" name="password" autoComplete="new-password" required autoFocus />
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
                            <button className="primary" type="submit" disabled={processing}>
                                {processing ? 'Saving…' : 'Reset password'}
                            </button>
                        </>
                    )}
                </Form>
            </section>
        </Layout>
    );
}
