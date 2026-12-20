import { Head, Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import { setSoundEnabled, soundEnabled, unlockAudio } from '../lib/sound';
import { syncSubscription, unsubscribe } from '../lib/push';
import type { SharedProps } from '../types';
import ConnectionStatus from './ConnectionStatus';
import { InstallButton } from './InstallApp';
import ThemeMenu from './ThemeMenu';
import Toasts from './Toasts';

interface Props {
    /** Public pages leave this out, since their routes set a title search engines see too. */
    title?: string;
    children: ReactNode;
    /** Extra header buttons for the current page, like the room badge. */
    actions?: ReactNode;
    inRoom?: boolean;
    /** A game played on this device, which needs no connection to the server. */
    local?: boolean;
}

const icons = {
    volume: 'M3 9h4l5-4v14l-5-4H3z M16 8q4 4 0 8 M19 5q7 7 0 14',
    muted: 'M3 9h4l5-4v14l-5-4H3z M16 9l6 6m-6 0 6-6',
    people: 'M3 20v-2a5 5 0 0 1 5-5h2a5 5 0 0 1 5 5v2 M9 10a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7 M16 4q6 3 0 6m1 4q5 1 4 6',
    trophy: 'M7 3h10v5q0 7-5 7T7 8z M7 5H3q0 7 5 7m9-7h4q0 7-5 7m-4 3v5m-4 1h8',
    book: 'M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14',
    profile: 'M12 12a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9 M4 21q0-6 8-6t8 6',
    account:
        'M3 7h3m5 0h10M3 17h10m5 0h3M8.5 9.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5m7 10a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5',
    exit: 'M10 4H4v16h6m-1-8h12m-5-5 5 5-5 5',
    home: 'M2 11l10-8 10 8M5 10v11h5v-7h4v7h5V10',
};
function Icon({ name }: { name: keyof typeof icons }) {
    return (
        <svg
            width="17"
            height="17"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.85"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
        >
            <path d={icons[name]} />
        </svg>
    );
}

let syncedUserId: string | null = null;

export default function Layout({ title, children, actions, inRoom = false, local = false }: Props) {
    const {
        component,
        props: { auth, friendRequests, name, vapidPublicKey },
    } = usePage<SharedProps>();
    const [menuOpen, setMenuOpen] = useState(false);
    const [themeOpen, setThemeOpen] = useState(false);
    const [sound, setSound] = useState(true);

    useEffect(() => setSound(soundEnabled()), []);

    const userId = auth.user?.id ?? null;
    useEffect(() => {
        if (!userId || !vapidPublicKey || !('serviceWorker' in navigator)) return;
        const sync = () => void syncSubscription().catch(() => undefined);
        if (syncedUserId !== userId) {
            syncedUserId = userId;
            sync();
        }

        const onMessage = (event: MessageEvent<{ type?: string }>) => {
            if (event.data?.type === 'push-subscription-changed') sync();
        };
        navigator.serviceWorker.addEventListener('message', onMessage);
        return () => navigator.serviceWorker.removeEventListener('message', onMessage);
    }, [userId, vapidPublicKey]);

    useEffect(() => {
        document.addEventListener('pointerdown', unlockAudio, { passive: true });
        document.addEventListener('keydown', unlockAudio);
        return () => {
            document.removeEventListener('pointerdown', unlockAudio);
            document.removeEventListener('keydown', unlockAudio);
        };
    }, []);

    useEffect(() => {
        document.body.classList.toggle('room-active', inRoom);
        return () => document.body.classList.remove('room-active');
    }, [inRoom]);

    useEffect(() => {
        if (!menuOpen && !themeOpen) return;
        function close() {
            setMenuOpen(false);
            setThemeOpen(false);
        }
        function outside(event: PointerEvent) {
            if (event.target instanceof Element && !event.target.closest('header')) close();
        }
        function escape(event: KeyboardEvent) {
            if (event.key === 'Escape') {
                close();
                document
                    .querySelector<HTMLElement>(
                        themeOpen && matchMedia('(min-width:1101px)').matches ? '.theme-button' : '.game-menu-button',
                    )
                    ?.focus();
            }
        }
        document.addEventListener('pointerdown', outside);
        document.addEventListener('keydown', escape);
        return () => {
            document.removeEventListener('pointerdown', outside);
            document.removeEventListener('keydown', escape);
        };
    }, [menuOpen, themeOpen]);

    const toggleSound = () => {
        setSoundEnabled(!sound);
        setSound(!sound);
    };

    const logout = async () => {
        if (
            auth.user?.guest &&
            !confirm('Log out of your guest account? It will be deleted, with its games and friends.')
        ) {
            return;
        }
        await unsubscribe().catch(() => undefined);
        router.post('/logout');
    };

    return (
        <>
            {title && <Head title={`${title} · ${name}`} />}
            <header className={menuOpen ? 'game-menu-open' : ''}>
                <h1>
                    <Link href="/">
                        OPEN<span>7</span>
                    </Link>
                </h1>
                {!auth.user && component === 'Auth/Login' && (
                    <button type="button" aria-pressed={sound} onClick={toggleSound}>
                        <Icon name={sound ? 'volume' : 'muted'} />
                        {sound ? 'Sound on' : 'Sound off'}
                    </button>
                )}
                {/* Signed out there's no menu, so the table's own buttons share the header and the sound toggle is just its icon. */}
                {!auth.user && local && (
                    <div className="local-header-actions">
                        <button
                            type="button"
                            aria-pressed={sound}
                            aria-label={sound ? 'Sound on' : 'Sound off'}
                            onClick={toggleSound}
                        >
                            <Icon name={sound ? 'volume' : 'muted'} />
                        </button>
                        {actions}
                    </div>
                )}
                {auth.user && (
                    <>
                        <button
                            className="game-menu-button"
                            type="button"
                            aria-expanded={menuOpen}
                            onClick={() => {
                                setThemeOpen(false);
                                setMenuOpen(!menuOpen);
                            }}
                        >
                            <span className="menu-cards" aria-hidden="true">
                                <i></i>
                                <i></i>
                                <i></i>
                            </span>
                            <span>Menu</span>
                        </button>
                        <nav className="header-actions" aria-label="Game controls" onClick={() => setMenuOpen(false)}>
                            <div className="game-menu-heading">
                                <span>{inRoom ? 'Your table' : 'Game menu'}</span>
                                <button type="button" aria-label="Close game menu">
                                    ✕
                                </button>
                            </div>
                            <button
                                type="button"
                                aria-pressed={sound}
                                onClick={(event) => {
                                    event.stopPropagation();
                                    toggleSound();
                                }}
                            >
                                <Icon name={sound ? 'volume' : 'muted'} />
                                {sound ? 'Sound on' : 'Sound off'}
                            </button>
                            <button
                                className="theme-button"
                                type="button"
                                aria-expanded={themeOpen}
                                onClick={() => setThemeOpen(!themeOpen)}
                            >
                                Theme
                            </button>
                            {inRoom ? (
                                <>
                                    <Link as="button" href="/">
                                        <Icon name="home" />
                                        Lobby
                                    </Link>
                                    {/* A new tab, so reading the rules doesn't leave the game. */}
                                    <button type="button" onClick={() => window.open('/how-to-play', '_blank')}>
                                        <Icon name="book" />
                                        How to play
                                    </button>
                                </>
                            ) : (
                                <>
                                    <Link as="button" href="/friends">
                                        <Icon name="people" />
                                        Friends
                                        {friendRequests > 0 && (
                                            <span
                                                className="nav-badge"
                                                aria-label={`${friendRequests} friend requests`}
                                            >
                                                {friendRequests}
                                            </span>
                                        )}
                                    </Link>
                                    <Link as="button" href="/rankings" id="leaderboardBtn">
                                        <Icon name="trophy" />
                                        Rankings
                                    </Link>
                                    <Link as="button" href="/how-to-play">
                                        <Icon name="book" />
                                        How to play
                                    </Link>
                                    <Link as="button" href={`/players/${auth.user.id}`}>
                                        <Icon name="profile" />
                                        Profile
                                    </Link>
                                    <Link as="button" href="/account/edit">
                                        <Icon name="account" />
                                        Account
                                    </Link>
                                    <InstallButton />
                                    <button id="logoutBtn" type="button" onClick={() => void logout()}>
                                        <Icon name="exit" />
                                        Log out
                                    </button>
                                </>
                            )}
                            {actions}
                        </nav>
                        {themeOpen && <ThemeMenu onClose={() => setThemeOpen(false)} />}
                    </>
                )}
            </header>
            <main>{children}</main>
            <Toasts user={auth.user} />
            {auth.user && !local && <ConnectionStatus />}
        </>
    );
}
