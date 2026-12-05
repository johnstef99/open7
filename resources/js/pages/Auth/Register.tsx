import { Form, Link } from '@inertiajs/react';

import { InstallCard } from '../../components/InstallApp';
import Layout from '../../components/Layout';
import LegalLinks from '../../components/LegalLinks';

export default function Register() {
    return (
        <Layout title="Create an account">
            <section className="panel auth-panel">
                <h2>Join the table</h2>
                <Form action="/register" method="post" resetOnError={['password', 'password_confirmation']}>
                    {({ errors, processing }) => (
                        <>
                            <label className="field">
                                Display name
                                <input name="name" autoComplete="nickname" maxLength={24} required autoFocus />
                            </label>
                            {errors.name && <p className="error">{errors.name}</p>}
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
                            <p className="muted legal-note">
                                By creating an account you agree to the <Link href="/terms">terms</Link> and{' '}
                                <Link href="/privacy">privacy policy</Link>.
                            </p>
                            <button className="primary" type="submit" disabled={processing}>
                                {processing ? 'Creating account…' : 'Create account'}
                            </button>
                        </>
                    )}
                </Form>
                <p className="muted">
                    Already playing? <Link href="/login">Log in</Link>
                </p>
                <InstallCard />
                <LegalLinks />
            </section>
        </Layout>
    );
}
