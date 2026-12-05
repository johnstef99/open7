import { send } from './http';

export type PushState = 'unsupported' | 'install-first' | 'blocked' | 'off' | 'on';

function base64UrlBytes(value: string): Uint8Array<ArrayBuffer> {
    const padding = '='.repeat((4 - (value.length % 4)) % 4);
    const binary = atob((value + padding).replace(/-/g, '+').replace(/_/g, '/'));
    return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

const isIos = () => /iphone|ipad|ipod/i.test(navigator.userAgent);
const isStandalone = () => matchMedia('(display-mode: standalone)').matches;

async function registration(): Promise<ServiceWorkerRegistration | null> {
    if (!('serviceWorker' in navigator) || !('PushManager' in window)) return null;
    return navigator.serviceWorker.ready;
}

export async function pushState(): Promise<PushState> {
    if (isIos() && !isStandalone()) return 'install-first';
    const worker = await registration();
    if (!worker || !('Notification' in window)) return 'unsupported';
    if (Notification.permission === 'denied') return 'blocked';

    return (await worker.pushManager.getSubscription()) ? 'on' : 'off';
}

export async function subscribe(publicKey: string): Promise<void> {
    const worker = await registration();
    if (!worker) throw new Error('This browser does not support notifications.');
    if ((await Notification.requestPermission()) !== 'granted')
        throw new Error('Notification permission was not granted.');

    const subscription = await worker.pushManager.subscribe({
        userVisibleOnly: true,
        applicationServerKey: base64UrlBytes(publicKey),
    });
    await save(subscription);
}

/** Saves this browser's current subscription again, so one the browser replaced keeps receiving notifications. */
export async function syncSubscription(): Promise<void> {
    const subscription = await (await registration())?.pushManager.getSubscription();
    if (subscription) await save(subscription);
}

async function save(subscription: PushSubscription): Promise<void> {
    const { endpoint, keys } = subscription.toJSON();
    const response = await send('/push-subscription', 'POST', { endpoint, p256dh: keys?.p256dh, auth: keys?.auth });
    if (!response.ok) throw new Error('Could not save the subscription.');
}

export async function unsubscribe(): Promise<void> {
    const subscription = await (await registration())?.pushManager.getSubscription();
    if (!subscription) return;
    await send('/push-subscription', 'DELETE', { endpoint: subscription.endpoint });
    await subscription.unsubscribe();
}
