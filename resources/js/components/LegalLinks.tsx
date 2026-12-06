import { Link } from '@inertiajs/react';

export default function LegalLinks() {
    return (
        <p className="legal-links">
            <Link href="/how-to-play">How to play</Link> · <Link href="/privacy">Privacy</Link> ·{' '}
            <Link href="/terms">Terms</Link>
        </p>
    );
}
