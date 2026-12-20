const CACHE_NAME = 'open7-static-v34';
const OFFLINE_PAGE = '/offline.html';
// Games against bots and pass-and-play run in the browser, so this page and its scripts are kept for offline use.
const PLAY_PAGE = '/play';
const PLAY_ENTRIES = ['resources/js/app.tsx', 'resources/js/pages/Play.tsx'];
// Matches ART_VERSION in resources/js/lib/cards.ts. Card art is versioned by query string, so a cached copy never goes stale.
const CARD_ART_VERSION = 6;
const CARDS = [
    'freeze',
    'flip-three',
    'second-chance',
    'classic/back',
    'classic/number-0',
    'classic/number-1',
    'classic/number-2',
    'classic/number-3',
    'classic/number-4',
    'classic/number-5',
    'classic/number-6',
    'classic/number-7',
    'classic/number-8',
    'classic/number-9',
    'classic/number-10',
    'classic/number-11',
    'classic/number-12',
    'classic/plus-2',
    'classic/plus-4',
    'classic/plus-6',
    'classic/plus-8',
    'classic/plus-10',
    'classic/times-2',
    'vengeance/zero',
    'vengeance/number-13',
    'vengeance/unlucky-7',
    'vengeance/lucky-13',
    'vengeance/divide-2',
    'vengeance/minus-2',
    'vengeance/minus-4',
    'vengeance/minus-6',
    'vengeance/minus-8',
    'vengeance/minus-10',
    'vengeance/just-one-more',
    'vengeance/flip-four',
    'vengeance/steal',
    'vengeance/swap',
    'vengeance/discard',
];
const STATIC_ASSETS = [
    OFFLINE_PAGE,
    '/manifest.webmanifest',
    '/assets/icons/icon-192.png',
    '/assets/icons/icon-512.png',
    '/assets/icons/icon-maskable-512.png',
    '/assets/icons/apple-touch-icon.png',
    ...CARDS.flatMap((card) => [
        `/assets/cards/${card}.png?v=${CARD_ART_VERSION}`,
        `/assets/cards/${card}-160.png?v=${CARD_ART_VERSION}`,
    ]),
];

self.addEventListener('install', (event) => {
    event.waitUntil(
        caches
            .open(CACHE_NAME)
            .then((cache) => cache.addAll(STATIC_ASSETS))
            .then(() => cacheOfflinePlay().catch(() => undefined)),
    );
    self.skipWaiting();
});

// Open pages ask for this on load, so the offline copy follows each deploy.
self.addEventListener('message', (event) => {
    if (event.data?.type === 'cache-offline-play') event.waitUntil(cacheOfflinePlay().catch(() => undefined));
});

/** Saves the offline play page with the built scripts, styles, and game engine it loads. */
async function cacheOfflinePlay() {
    const page = await fetch(PLAY_PAGE, { credentials: 'same-origin' });
    if (!page.ok || page.redirected) return;

    // The Vite dev server has no manifest, so only built assets are kept offline.
    const response = await fetch('/build/manifest.json', { cache: 'no-cache' });
    const manifest = response.ok ? await response.json() : {};
    const files = new Set();
    const collect = (key) => {
        const chunk = manifest[key];
        if (!chunk || files.has(chunk.file)) return;
        files.add(chunk.file);
        for (const file of [...(chunk.css ?? []), ...(chunk.assets ?? [])]) files.add(file);
        for (const imported of chunk.imports ?? []) collect(imported);
    };
    PLAY_ENTRIES.forEach(collect);

    const cache = await caches.open(CACHE_NAME);
    // Built file names change with their contents, so one already cached never needs fetching again.
    for (const file of files) {
        const url = `/build/${file}`;
        if (!(await cache.match(url))) await cache.add(url);
    }
    await cache.put(PLAY_PAGE, page);
}

self.addEventListener('activate', (event) => {
    event.waitUntil(
        caches
            .keys()
            .then((keys) => Promise.all(keys.filter((key) => key !== CACHE_NAME).map((key) => caches.delete(key))))
            .then(() => self.clients.claim()),
    );
});

self.addEventListener('fetch', (event) => {
    const request = event.request;
    const url = new URL(request.url);

    if (request.mode === 'navigate' && url.pathname === PLAY_PAGE) {
        event.respondWith(
            fetch(request)
                .then((response) => {
                    if (response.ok && !response.redirected) {
                        const copy = response.clone();
                        event.waitUntil(caches.open(CACHE_NAME).then((cache) => cache.put(PLAY_PAGE, copy)));
                    }
                    return response;
                })
                .catch(() => caches.match(PLAY_PAGE).then((cached) => cached ?? caches.match(OFFLINE_PAGE))),
        );
        return;
    }

    // Other pages always come from the server, which holds online games; offline, a page explains why it can't load.
    if (request.mode === 'navigate') {
        event.respondWith(fetch(request).catch(() => caches.match(OFFLINE_PAGE)));
        return;
    }

    // Fonts never change at a given URL, so the copy kept for offline play is always good to use.
    if (request.method === 'GET' && url.origin === 'https://fonts.bunny.net') {
        event.respondWith(
            caches.match(request).then(
                (cached) =>
                    cached ??
                    fetch(request).then((response) => {
                        const copy = response.clone();
                        event.waitUntil(caches.open(CACHE_NAME).then((cache) => cache.put(request, copy)));
                        return response;
                    }),
            ),
        );
        return;
    }

    if (
        request.method !== 'GET' ||
        url.origin !== self.location.origin ||
        !(url.pathname.startsWith('/assets/') || url.pathname.startsWith('/build/'))
    )
        return;

    event.respondWith(
        caches.match(request).then((cached) => {
            // Card URLs are versioned. Avoid revalidating them on every DOM render;
            // WebKit can briefly drop a background image while replacing its response.
            if (cached && url.pathname.startsWith('/assets/cards/')) return cached;
            const fresh = fetch(request).then((response) => {
                if (response.ok) {
                    const copy = response.clone();
                    caches.open(CACHE_NAME).then((cache) => cache.put(request, copy));
                }
                return response;
            });
            if (!cached) return fresh;
            event.waitUntil(fresh.catch(() => undefined));
            return cached;
        }),
    );
});

self.addEventListener('push', (event) => {
    let message = {};
    try {
        message = event.data?.json() ?? {};
    } catch {
        /* show a generic visible notification */
    }
    const title = typeof message.title === 'string' ? message.title : 'Open7';
    const options = {
        body: typeof message.body === 'string' ? message.body : 'A player is ready for a game.',
        icon: typeof message.icon === 'string' ? message.icon : '/assets/icons/icon-192.png',
        badge: typeof message.badge === 'string' ? message.badge : '/assets/icons/icon-192.png',
        tag: typeof message.tag === 'string' ? message.tag : 'open7-availability',
        data: { url: typeof message.url === 'string' ? message.url : '/' },
    };
    event.waitUntil(self.registration.showNotification(title, options));
});

// Browsers sometimes replace a push subscription. Subscribe again with the same key, then let open pages save it,
// since only a page can make the signed-in request that stores it.
self.addEventListener('pushsubscriptionchange', (event) => {
    event.waitUntil(
        (async () => {
            const applicationServerKey = event.oldSubscription?.options?.applicationServerKey;
            if (!event.newSubscription && applicationServerKey) {
                await self.registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey });
            }
            const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
            for (const client of windows) client.postMessage({ type: 'push-subscription-changed' });
        })().catch(() => undefined),
    );
});

self.addEventListener('notificationclick', (event) => {
    event.notification.close();
    const target = new URL(event.notification.data?.url ?? '/', self.location.origin).href;
    event.waitUntil(
        (async () => {
            const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
            for (const client of windows) {
                if (new URL(client.url).origin !== self.location.origin) continue;
                if ('navigate' in client) await client.navigate(target);
                return client.focus();
            }
            return self.clients.openWindow(target);
        })(),
    );
});
