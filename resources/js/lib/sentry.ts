import * as Sentry from '@sentry/react';

const dsn: string | undefined = import.meta.env.VITE_SENTRY_DSN;

if (typeof window !== 'undefined' && dsn) {
    const local = import.meta.env.DEV;

    Sentry.init({
        dsn,
        environment: local ? 'local' : 'production',
        integrations: [
            Sentry.browserTracingIntegration(),
            Sentry.replayIntegration(),
            Sentry.consoleLoggingIntegration({ levels: ['warn', 'error'] }),
        ],
        tracesSampleRate: local ? 1.0 : 0.1,
        replaysSessionSampleRate: local ? 1.0 : 0.1,
        replaysOnErrorSampleRate: 1.0,
    });
}
