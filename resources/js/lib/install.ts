import { useSyncExternalStore } from 'react';

interface InstallPromptEvent extends Event {
    prompt(): Promise<void>;
    userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>;
}

interface InstallState {
    installed: boolean;
    prompt: InstallPromptEvent | null;
}

const isStandalone = () =>
    matchMedia('(display-mode: standalone)').matches ||
    (navigator as Navigator & { standalone?: boolean }).standalone === true;

let state: InstallState = { installed: false, prompt: null };
const listeners = new Set<() => void>();

function update(next: Partial<InstallState>) {
    state = { ...state, ...next };
    listeners.forEach((listener) => listener());
}

// Chrome fires `beforeinstallprompt` once, early, so it's captured when the app boots rather than when a page mounts.
if (typeof window !== 'undefined') {
    state.installed = isStandalone();
    window.addEventListener('beforeinstallprompt', (event) => {
        event.preventDefault();
        update({ prompt: event as InstallPromptEvent });
    });
    window.addEventListener('appinstalled', () => update({ installed: true, prompt: null }));
    matchMedia('(display-mode: standalone)').addEventListener('change', () => update({ installed: isStandalone() }));
}

const serverState: InstallState = { installed: true, prompt: null };

export function useInstall(): InstallState {
    return useSyncExternalStore(
        (listener) => {
            listeners.add(listener);
            return () => listeners.delete(listener);
        },
        () => state,
        () => serverState,
    );
}

/** Opens the browser's own install prompt, which can only be used once. */
export async function promptInstall(): Promise<'accepted' | 'dismissed' | null> {
    const prompt = state.prompt;
    if (!prompt) return null;
    update({ prompt: null });
    await prompt.prompt();
    return (await prompt.userChoice).outcome;
}
