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
}

let syncedUserId: string | null = null;

export default function Layout({ title, children, actions, inRoom = false }: Props) {
    const { auth, friendRequests, name, vapidPublicKey } = usePage<SharedProps>().props;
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
                {auth.user && (
                    <>
                        <button
                            className="game-menu-button"
                            type="button"
                            aria-expanded={menuOpen}
                            onClick={() => setMenuOpen(!menuOpen)}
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
                                <span>Your table</span>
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
                                        Lobby
                                    </Link>
                                    {/* A new tab, so reading the rules doesn't leave the game. */}
                                    <button type="button" onClick={() => window.open('/how-to-play', '_blank')}>
                                        How to play
                                    </button>
                                </>
                            ) : (
                                <>
                                    <Link as="button" href="/friends">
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
                                        Rankings
                                    </Link>
                                    <Link as="button" href="/how-to-play">
                                        How to play
                                    </Link>
                                    <Link as="button" href={`/players/${auth.user.id}`}>
                                        Profile
                                    </Link>
                                    <Link as="button" href="/account/edit">
                                        Account
                                    </Link>
                                    <InstallButton />
                                    <button id="logoutBtn" type="button" onClick={() => void logout()}>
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
            {auth.user && <ConnectionStatus />}
        </>
    );
}
