import { Form, Link } from '@inertiajs/react';

import Layout from '../../components/Layout';
import LegalLinks from '../../components/LegalLinks';

export default function Guest() {
    return (
        <Layout title="Play as guest">
            <section className="panel auth-panel">
                <h2>Play as guest</h2>
                <Form action="/guest" method="post">
                    {({ errors, processing }) => (
                        <>
                            <label className="field">
                                Display name
                                <input
                                    name="name"
                                    autoComplete="nickname"
                                    minLength={2}
                                    maxLength={24}
                                    required
                                    autoFocus
                                />
                            </label>
                            {errors.name && <p className="error">{errors.name}</p>}
                            <button className="primary" type="submit" disabled={processing}>
                                {processing ? 'Starting…' : 'Start playing'}
                            </button>
                        </>
                    )}
                </Form>
                <p className="muted">You can save your account with an email later.</p>
                <p className="muted">
                    Have an account? <Link href="/login">Log in</Link>
                </p>
                <LegalLinks />
            </section>
        </Layout>
    );
}
