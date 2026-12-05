import { Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

export default function Terms({ contactEmail }: { contactEmail: string }) {
    return (
        <Layout title="Terms">
            <article className="panel page-panel legal">
                <h2>Terms</h2>
                <p className="muted">Last updated 5 December 2026</p>

                <p>
                    These terms cover playing Open7 on this site. By creating an account you agree to them and to our{' '}
                    <Link href="/privacy">privacy policy</Link>.
                </p>

                <h3>The game</h3>
                <p>
                    Open7 is a free, independent card game made for fun. It isn’t affiliated with any card game
                    publisher. There’s no real money involved: points, wins and rankings have no value outside the game.
                </p>

                <h3>Your account</h3>
                <ul>
                    <li>Use an email address you own, and keep your password to yourself.</li>
                    <li>One account per person, and you’re responsible for what happens on it.</li>
                    <li>You must be at least 13, or older if your country requires it.</li>
                </ul>

                <h3>Playing fair</h3>
                <ul>
                    <li>
                        No cheating, no scripts or bots playing for you, and no exploiting bugs. Please report them.
                    </li>
                    <li>Be decent to other players. No harassment, and no spamming invites or friend requests.</li>
                    <li>Pick a name that isn’t offensive and doesn’t pretend to be someone else.</li>
                </ul>
                <p>
                    We may rename, suspend or remove accounts that break these rules, and remove the games they played
                    from the rankings.
                </p>

                <h3>No guarantees</h3>
                <p>
                    We run Open7 on a best-effort basis. The game may change, be unavailable, or lose a game in
                    progress, and it may shut down. It’s provided “as is”, without warranties, and to the extent the law
                    allows, we aren’t liable for any loss that comes from using it.
                </p>

                <h3>The code</h3>
                <p>
                    Open7’s source code is open and published under the MIT licence. That licence covers the code. These
                    terms cover playing on this site.
                </p>

                <h3>Leaving</h3>
                <p>
                    You can stop playing and delete your account at any time in{' '}
                    <Link href="/account/edit">Account settings</Link>.
                </p>

                <h3>Changes and contact</h3>
                <p>
                    If we change these terms, we’ll update the date at the top. Questions? Write to{' '}
                    <a href={`mailto:${contactEmail}`}>{contactEmail}</a>.
                </p>
            </article>
        </Layout>
    );
}
