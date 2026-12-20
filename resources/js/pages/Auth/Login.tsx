import PracticeHand from '../../components/PracticeHand';
import { Form, Link } from '@inertiajs/react';

import { InstallCard } from '../../components/InstallApp';
import Layout from '../../components/Layout';
import LegalLinks from '../../components/LegalLinks';

export default function Login() {
    return (
        <Layout>
            <div className="welcome">
                <PracticeHand />
                <section className="panel auth-panel">
                    <h2>Welcome back</h2>
                    <Form action="/login" method="post" resetOnError={['password']}>
                        {({ errors, processing }) => (
                            <>
                                <label className="field">
                                    Email
                                    <input type="email" name="email" autoComplete="email" required autoFocus />
                                </label>
                                {errors.email && <p className="error">{errors.email}</p>}
                                <label className="field">
                                    Password
                                    <input type="password" name="password" autoComplete="current-password" required />
                                </label>
                                <label className="opt">
                                    <input type="checkbox" name="remember" value="true" defaultChecked /> Remember me
                                </label>
                                <button className="primary" type="submit" disabled={processing}>
                                    {processing ? 'Logging in…' : 'Log in'}
                                </button>
                            </>
                        )}
                    </Form>
                    <p className="muted">
                        <Link href="/forgot-password">Forgot your password?</Link>
                    </p>
                    <p className="muted">
                        New here? <Link href="/register">Create an account</Link>
                    </p>
                    <Link href="/guest" as="button" className="guest-button">
                        Play as guest
                    </Link>
                    <p className="muted">
                        No connection? <Link href="/play">Play offline</Link> against bots or with friends on one
                        device.
                    </p>
                    <InstallCard />
                    <LegalLinks />
                </section>
            </div>
        </Layout>
    );
}
