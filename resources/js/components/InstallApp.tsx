import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import { promptInstall, useInstall } from '../lib/install';

type Device = 'ios' | 'android' | 'desktop' | 'mac';
type Icon = 'share' | 'plus' | 'menu' | 'download' | 'check';

const ICONS: Record<Icon, ReactNode> = {
    share: <path d="M12 16V3m-4 4 4-4 4 4M7 10H4v11h16V10h-3" />,
    plus: (
        <>
            <rect x="4" y="4" width="16" height="16" rx="3" />
            <path d="M12 8v8m-4-4h8" />
        </>
    ),
    menu: (
        <>
            <circle cx="12" cy="5" r="1" />
            <circle cx="12" cy="12" r="1" />
            <circle cx="12" cy="19" r="1" />
        </>
    ),
    download: <path d="M12 3v12m-4-4 4 4 4-4M4 16v5h16v-5" />,
    check: <path d="m5 12 4 4L19 6" />,
};

const GUIDES: Record<Device, { label: string; steps: [Icon, string, string][]; help: string }> = {
    ios: {
        label: 'iPhone / iPad · Safari',
        steps: [
            [
                'share',
                'Open the Share menu',
                'In Safari, tap Share (the square with an arrow). It may be inside the More (…) menu.',
            ],
            ['plus', 'Add to Home Screen', 'Scroll down the share sheet and tap Add to Home Screen.'],
            ['check', 'Tap Add', 'If shown, keep Open as Web App on. Then open Open7 from your home screen.'],
        ],
        help: 'Don’t see the option? Open this page in Safari and try again. You may find it under Edit Actions in the share sheet.',
    },
    android: {
        label: 'Android · Chrome',
        steps: [
            ['menu', 'Open the browser menu', 'In Chrome, tap the three dots (⋮).'],
            ['plus', 'Install the app', 'Tap Add to Home screen or Install app, then choose Install if asked.'],
            [
                'check',
                'Ready for your next game',
                'Confirm the prompt, then open Open7 from your home screen or app drawer.',
            ],
        ],
        help: 'Menu wording varies by browser. If you’re inside another app, open this page in Chrome first.',
    },
    desktop: {
        label: 'Computer · Chrome / Edge',
        steps: [
            [
                'download',
                'Find the install icon',
                'In Chrome or Edge, look for the install icon at the right of the address bar.',
            ],
            ['plus', 'Choose Install', 'Click the icon, then confirm Install in the browser’s prompt.'],
            ['check', 'Launch Open7', 'Find Open7 in your computer’s apps and pin it for quick access.'],
        ],
        help: 'No install icon? Check the browser menu for Install Open7 or Apps. If unavailable, try Chrome or Edge, or choose the Safari guide on Mac.',
    },
    mac: {
        label: 'Mac · Safari',
        steps: [
            ['share', 'Open the File menu', 'In Safari on macOS Sonoma or later, click File in the menu bar.'],
            ['plus', 'Choose Add to Dock', 'Keep the name Open7 and click Add.'],
            ['check', 'Keep your seat handy', 'Click the Open7 icon in your Dock to open the app.'],
        ],
        help: 'You can also find Add to Dock in Safari’s Share menu. On older macOS versions, try Chrome or Edge.',
    },
};

const DISMISSED_KEY = 'open7-install-dismissed-until';
const DISMISS_FOR = 7 * 24 * 60 * 60 * 1000;

function guessDevice(): Device {
    const ua = navigator.userAgent;
    if (/iphone|ipad|ipod/i.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1)) return 'ios';
    if (/Android/.test(ua)) return 'android';
    if (/Macintosh/.test(ua) && /Safari/.test(ua) && !/Chrome|Chromium|Edg/.test(ua)) return 'mac';
    return 'desktop';
}

function InstallGuide({ open, onClose }: { open: boolean; onClose: () => void }) {
    const dialog = useRef<HTMLDialogElement>(null);
    const { installed, prompt } = useInstall();
    const [device, setDevice] = useState<Device>('desktop');
    const [result, setResult] = useState('');
    const guide = GUIDES[device];

    useEffect(() => setDevice(guessDevice()), []);

    useEffect(() => {
        const element = dialog.current;
        if (!element) return;
        if (open && !installed && !element.open) {
            setResult('');
            element.showModal();
        }
        if ((!open || installed) && element.open) element.close();
    }, [open, installed]);

    const closeOnBackdrop = (event: MouseEvent<HTMLDialogElement>) => {
        const bounds = event.currentTarget.getBoundingClientRect();
        const outside =
            event.clientX < bounds.left ||
            event.clientX > bounds.right ||
            event.clientY < bounds.top ||
            event.clientY > bounds.bottom;
        if (event.target === event.currentTarget && outside) onClose();
    };

    const install = async () => {
        try {
            const outcome = await promptInstall();
            setResult(
                outcome === 'accepted'
                    ? 'Installation requested. Follow your browser’s instructions to finish.'
                    : 'No problem — you can install later using the steps above.',
            );
        } catch {
            setResult('Couldn’t open the install prompt. Use the browser steps above instead.');
        }
    };

    // A portal keeps the dialog visible when it's opened from the header menu, which hides itself on small screens.
    return createPortal(
        <dialog
            ref={dialog}
            className="install-dialog"
            aria-labelledby="installTitle"
            onClose={onClose}
            onClick={closeOnBackdrop}
        >
            <button type="button" className="install-close" aria-label="Close install guide" onClick={onClose}>
                ×
            </button>
            <div className="install-heading">
                <img src="/assets/icons/icon-192.png" alt="" width="64" height="64" />
                <p className="install-kicker">OPEN7, READY TO PLAY</p>
                <h2 id="installTitle">A seat on your home screen</h2>
                <p>
                    Open Open7 like any other app.
                    <br />
                    No app store needed.
                </p>
            </div>
            <label className="install-device-label" htmlFor="installDevice">
                Installation guide
            </label>
            <select id="installDevice" value={device} onChange={(event) => setDevice(event.target.value as Device)}>
                {Object.entries(GUIDES).map(([value, { label }]) => (
                    <option key={value} value={value}>
                        {label}
                    </option>
                ))}
            </select>
            <ol className="install-steps">
                {guide.steps.map(([icon, title, description], index) => (
                    <li key={title}>
                        <div className="install-step-icon">
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.8"
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                aria-hidden="true"
                            >
                                {ICONS[icon]}
                            </svg>
                            <span>{index + 1}</span>
                        </div>
                        <div>
                            <strong>{title}</strong>
                            <p>{description}</p>
                        </div>
                    </li>
                ))}
            </ol>
            <p className="install-help">{guide.help}</p>
            <p className="install-result" role="status">
                {result}
            </p>
            {prompt && (
                <button type="button" className="primary install-native" onClick={() => void install()}>
                    Install Open7
                </button>
            )}
            <button type="button" className="install-done" onClick={onClose}>
                Got it
            </button>
            <p className="install-footnote">Free to install · Internet needed to play</p>
        </dialog>,
        document.body,
    );
}

/** The header menu's way into the install guide. */
export function InstallButton() {
    const { installed } = useInstall();
    const [open, setOpen] = useState(false);

    if (installed) return null;

    return (
        <>
            <button
                id="installAppBtn"
                type="button"
                aria-haspopup="dialog"
                onClick={(event) => {
                    event.stopPropagation();
                    setOpen(true);
                }}
            >
                <svg
                    aria-hidden="true"
                    width="17"
                    height="17"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.85"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                >
                    <path d="M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5" />
                </svg>
                Install app
            </button>
            <InstallGuide open={open} onClose={() => setOpen(false)} />
        </>
    );
}

/** An invitation to install, which a player can put off for a week. */
export function InstallCard() {
    const { installed } = useInstall();
    const [dismissed, setDismissed] = useState(true);
    const [open, setOpen] = useState(false);

    useEffect(() => {
        try {
            setDismissed(Date.now() < Number(localStorage.getItem(DISMISSED_KEY) ?? 0));
        } catch {
            setDismissed(false);
        }
    }, []);

    const dismiss = () => {
        setDismissed(true);
        try {
            localStorage.setItem(DISMISSED_KEY, String(Date.now() + DISMISS_FOR));
        } catch {
            // Without storage, the card stays hidden until the page reloads.
        }
    };

    if (installed) return null;

    return (
        <>
            {!dismissed && (
                <section className="install-card" aria-label="Install Open7">
                    <img src="/assets/icons/icon-192.png" alt="" width="48" height="48" />
                    <div className="install-card-copy">
                        <strong>Your next game, one tap away</strong>
                        <p>Add Open7 to your home screen.</p>
                    </div>
                    <button type="button" className="install-open" onClick={() => setOpen(true)}>
                        Get the app
                    </button>
                    <button
                        type="button"
                        className="install-dismiss"
                        aria-label="Dismiss install suggestion"
                        onClick={dismiss}
                    >
                        ×
                    </button>
                </section>
            )}
            <InstallGuide open={open} onClose={() => setOpen(false)} />
        </>
    );
}
