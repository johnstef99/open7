import { Form, router } from '@inertiajs/react';

import Layout from '../../components/Layout';

export default function VerifyEmail({ email }: { email: string }) {
    return (
        <Layout title="Verify your email">
            <section className="panel auth-panel">
                <h2>Check your inbox</h2>
                <p>
                    We sent a verification link to <strong>{email}</strong>. Open it to start playing.
                </p>
                <Form action="/verify-email" method="post">
                    {({ processing }) => (
                        <button className="primary" type="submit" disabled={processing}>
                            {processing ? 'Sending…' : 'Send a new link'}
                        </button>
                    )}
                </Form>
                <p className="muted">
                    Wrong address?{' '}
                    <button type="button" className="link-button" onClick={() => router.post('/logout')}>
                        Log out
                    </button>{' '}
                    and sign up again.
                </p>
            </section>
        </Layout>
    );
}
