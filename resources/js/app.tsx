import './lib/sentry';
import '../css/app.css';
import { createInertiaApp, router, socketId } from '@inertiajs/react';
import { echo as inertiaEcho } from '@inertiajs/react/echo';
import { configureEcho, echo } from '@laravel/echo-react';

import { applyTheme, savedTheme } from './components/ThemeMenu';
import { xsrfToken } from './lib/http';
import './lib/install';

configureEcho({
    broadcaster: 'reverb',
    namespace: false,
    channelAuthorization: {
        endpoint: '/broadcasting/auth',
        transport: 'ajax',
        headersProvider: () => ({ 'X-XSRF-TOKEN': xsrfToken() }),
    },
});

socketId.resolveUsing(() => echo().socketId());

void createInertiaApp({
    live: inertiaEcho(),
    serverHead: true,
    progress: {
        color: '#f2b33d',
    },
});

if (typeof window !== 'undefined') {
    applyTheme(savedTheme(), false);

    if ('serviceWorker' in navigator) {
        navigator.serviceWorker
            .register('/sw.js')
            .catch((error: unknown) => console.warn('Service worker registration failed', error));
        void navigator.serviceWorker.ready.then((registration) =>
            registration.active?.postMessage({ type: 'cache-offline-play' }),
        );
    }
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
