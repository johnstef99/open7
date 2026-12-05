import { router } from '@inertiajs/react';
import { useConnectionStatus } from '@laravel/echo-react';
import { useEffect, useRef, useState } from 'react';

/** How long a tab can sit in the background before it may have missed live updates. */
const STALE_AFTER_MS = 10_000;
/** How long the note about a request that never reached the server stays up. */
const FAILED_REQUEST_SHOWN_MS = 4_000;

/**
 * Live updates sent while the connection was down are gone, so the page reloads its props
 * when the connection comes back or a phone wakes the tab up.
 */
export default function ConnectionStatus() {
    const status = useConnectionStatus();
    const wasDown = useRef(false);
    const hiddenAt = useRef<number | null>(null);
    const [requestFailed, setRequestFailed] = useState(false);

    // A click sent while the network is down never reached the server, so nothing changed and it's safe to try again.
    useEffect(() => {
        let timer: ReturnType<typeof setTimeout> | undefined;
        const stop = router.on('networkError', (event) => {
            event.preventDefault();
            setRequestFailed(true);
            clearTimeout(timer);
            timer = setTimeout(() => setRequestFailed(false), FAILED_REQUEST_SHOWN_MS);
        });
        return () => {
            stop();
            clearTimeout(timer);
        };
    }, []);

    useEffect(() => {
        if (status === 'connected' && wasDown.current) router.reload();
        wasDown.current = status !== 'connected' && (wasDown.current || status !== 'connecting');
    }, [status]);

    useEffect(() => {
        const onVisibility = () => {
            if (document.visibilityState === 'hidden') {
                hiddenAt.current = Date.now();
                return;
            }
            if (hiddenAt.current !== null && Date.now() - hiddenAt.current > STALE_AFTER_MS) router.reload();
            hiddenAt.current = null;
        };
        document.addEventListener('visibilitychange', onVisibility);
        return () => document.removeEventListener('visibilitychange', onVisibility);
    }, []);

    if (status === 'reconnecting' || status === 'disconnected' || (status === 'connecting' && wasDown.current)) {
        return (
            <div className="connection-banner" role="status">
                Reconnecting…
            </div>
        );
    }
    if (status === 'failed') {
        return (
            <div className="connection-banner" role="status">
                Connection lost.{' '}
                <button type="button" className="link-button" onClick={() => window.location.reload()}>
                    Reload
                </button>
            </div>
        );
    }

    if (requestFailed) {
        return (
            <div className="connection-banner" role="status">
                Couldn’t reach the server. Check your connection and try again.
            </div>
        );
    }

    return null;
}
