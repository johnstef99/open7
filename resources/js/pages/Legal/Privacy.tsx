import { Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

export default function Privacy({ contactEmail }: { contactEmail: string }) {
    return (
        <Layout title="Privacy policy">
            <article className="panel page-panel legal">
                <h2>Privacy policy</h2>
                <p className="muted">Last updated 7 December 2026</p>

                <p>
                    Open7 is a free card game you play with friends in your browser. This page explains what we store
                    about you, why, and how to have it removed. “We” means whoever runs this copy of Open7.
                </p>

                <h3>What we store</h3>
                <ul>
                    <li>
                        <strong>Your account:</strong> your display name and email address, and your password, which is
                        stored only as a one-way hash.
                    </li>
                    <li>
                        <strong>Your games:</strong> the rooms you play in, your moves, and each finished game’s scores
                        and placings, which feed your profile and the rankings.
                    </li>
                    <li>
                        <strong>Your friends:</strong> friend requests, friendships, and the players you’ve blocked.
                    </li>
                    <li>
                        <strong>Notifications:</strong> if you turn them on, the address your browser gives us for
                        sending push notifications.
                    </li>
                    <li>
                        <strong>Technical data:</strong> a session cookie that keeps you signed in, and your IP address,
                        which we use briefly to limit repeated sign-ups and log-in attempts. Our server may log requests
                        for a short time to fix problems.
                    </li>
                    <li>
                        <strong>On your device only:</strong> your sound and colour settings, and whether you dismissed
                        the install suggestion. These stay in your browser and are never sent to us.
                    </li>
                </ul>

                <h3>What other players see</h3>
                <p>
                    Other players see your display name, your profile with its stats and recent games, and your place in
                    the rankings. They never see your email address.
                </p>
                <p>
                    Voice chat is off until you join it, and only connects you with friends in the same room. Your audio
                    goes straight between your browsers, so those friends’ browsers learn your IP address. When a direct
                    connection isn’t possible, the encrypted audio may pass through a relay server we run. We never
                    hear, record or store voice chat. Everyone in the room can see when you’re in voice.
                </p>

                <h3>Why we use it</h3>
                <p>
                    Only to run the game: signing you in, verifying your email, resetting your password, keeping score,
                    connecting you with friends, sending the notifications you asked for, and stopping abuse. We don’t
                    show ads, we don’t use analytics or tracking cookies, and we never sell your data. When something
                    breaks, we use error reports to find and fix it.
                </p>

                <h3>Who else handles it</h3>
                <ul>
                    <li>Our hosting provider, which runs the servers and database.</li>
                    <li>An email provider, which delivers verification and password-reset emails.</li>
                    <li>
                        Your browser’s push service (from Apple, Google or Mozilla, for example), which delivers
                        notifications if you turn them on.
                    </li>
                    <li>
                        Cloudflare’s public STUN server, which tells your browser its public IP address when you join
                        voice chat, so friends can reach you. It never carries your audio.
                    </li>
                    <li>Bunny Fonts, which serves the game’s font and so sees your IP address when the page loads.</li>
                    <li>
                        Sentry, which receives error reports and performance traces from our server and your browser.
                        When an error happens in your browser, it also gets a short recording of the page leading up to
                        it, with all text and inputs hidden. Reports include your browser, device, IP address and the
                        page you were on, and are deleted after a limited time.
                    </li>
                </ul>
                <p>
                    Our servers and Sentry are in the United States, so your data is stored there. Each provider is
                    bound by data protection terms, including the EU’s standard contractual clauses or the EU–US Data
                    Privacy Framework, which protect your data when it leaves the European Union.
                </p>

                <h3>How long we keep it</h3>
                <p>
                    We keep your data for as long as you have an account. Rooms close once everyone has left. When you
                    delete your account from <Link href="/account/edit">Account settings</Link>, we remove your account,
                    friendships, blocks, notification settings and game results straight away. Finished games you won
                    stay in the history without your name.
                </p>

                <h3>Your choices</h3>
                <p>
                    You can change your name and email or delete your account at any time in Account settings. To ask
                    for a copy of your data, or about anything on this page, write to{' '}
                    <a href={`mailto:${contactEmail}`}>{contactEmail}</a>.
                </p>

                <h3>Children</h3>
                <p>
                    Open7 isn’t meant for children under 13, or under the age your country requires to agree to this
                    policy yourself.
                </p>

                <h3>Changes</h3>
                <p>
                    If we change this policy, we’ll update the date at the top. If a change matters, we’ll tell you in
                    the game. See also our <Link href="/terms">terms</Link>.
                </p>
            </article>
        </Layout>
    );
}
