import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { type PushState, pushState, subscribe, unsubscribe } from '../lib/push';
import type { SharedProps } from '../types';

const MESSAGES: Record<PushState, string> = {
    unsupported: 'This browser does not support notifications.',
    'install-first': 'On iPhone or iPad, add Open7 to your Home Screen and open it there to enable notifications.',
    blocked: 'Notifications are blocked. Allow them in your browser settings.',
    off: 'Get a notification when a friend invites you to a game or accepts your friend request.',
    on: 'You’ll be notified when friends invite you to play or accept your friend request.',
};

export default function Notifications() {
    const { vapidPublicKey } = usePage<SharedProps>().props;
    const [state, setState] = useState<PushState | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);

    useEffect(() => {
        if (vapidPublicKey) void pushState().then(setState);
    }, [vapidPublicKey]);

    if (!vapidPublicKey || state === null) return null;

    const toggle = async () => {
        setBusy(true);
        setError(null);
        try {
            if (state === 'on') await unsubscribe();
            else await subscribe(vapidPublicKey);
            setState(await pushState());
        } catch (cause) {
            setError(cause instanceof Error ? cause.message : 'Could not update notifications.');
        } finally {
            setBusy(false);
        }
    };

    return (
        <section className="availability-callout">
            <div>
                <h3>Game notifications</h3>
                <p>{MESSAGES[state]}</p>
            </div>
            {(state === 'on' || state === 'off') && (
                <div className="availability-actions">
                    <button type="button" disabled={busy} onClick={() => void toggle()}>
                        {state === 'on' ? 'Turn off' : 'Enable notifications'}
                    </button>
                </div>
            )}
            {error && <p className="error">{error}</p>}
        </section>
    );
}
