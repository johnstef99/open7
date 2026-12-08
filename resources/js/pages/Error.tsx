import { Head, Link, usePage } from '@inertiajs/react';

import type { SharedProps } from '../types';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const TITLES: Record<number, string> = {
    403: 'Not allowed',
    404: 'Nothing here',
    419: 'Page expired',
    429: 'Slow down',
    503: 'Back soon',
};

const MESSAGES: Record<number, string> = {
    403: 'You don’t have access to this page.',
    404: 'This page doesn’t exist, or the room has closed.',
    419: 'This page sat open too long. Go back and try again.',
};

// Shared props may be missing on an error page, so this page stands alone instead of using Layout.
export default function Error({ error }: Props) {
    const title = TITLES[error.status] ?? 'Something went wrong';
    const name = usePage<Partial<SharedProps>>().props.name ?? 'Open7';

    return (
        <>
            <Head title={`${title} · ${name}`} />
            <header>
                <h1>
                    <Link href="/">
                        OPEN<span>7</span>
                    </Link>
                </h1>
            </header>
            <section className="panel auth-panel error-panel">
                <p className="error-status">Error {error.status}</p>
                <h2>{title}</h2>
                <p className="muted">{MESSAGES[error.status] ?? error.message}</p>
                <div className="error-actions">
                    <button type="button" onClick={() => window.history.back()}>
                        Go back
                    </button>
                    <Link as="button" className="primary" href="/">
                        Home
                    </Link>
                </div>
            </section>
        </>
    );
}
