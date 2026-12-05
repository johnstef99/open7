import { Form, Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

export default function ForgotPassword() {
    return (
        <Layout title="Forgot password">
            <section className="panel auth-panel">
                <h2>Forgot your password?</h2>
                <p className="muted">Enter your email and we’ll send you a link to choose a new one.</p>
                <Form action="/forgot-password" method="post">
                    {({ errors, processing }) => (
                        <>
                            <label className="field">
                                Email
                                <input type="email" name="email" autoComplete="email" required autoFocus />
                            </label>
                            {errors.email && <p className="error">{errors.email}</p>}
                            <button className="primary" type="submit" disabled={processing}>
                                {processing ? 'Sending…' : 'Send reset link'}
                            </button>
                        </>
                    )}
                </Form>
                <p className="muted">
                    Remembered it? <Link href="/login">Log in</Link>
                </p>
            </section>
        </Layout>
    );
}
