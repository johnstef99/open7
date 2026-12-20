import PracticeHand from '../../components/PracticeHand';
import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { InstallCard } from '../../components/InstallApp';
import Layout from '../../components/Layout';
import ModeOptions, { DEFAULT_OPTIONS, type RoomOptions } from '../../components/ModeOptions';
import Notifications from '../../components/Notifications';
import { CARD_ART, formatMode } from '../../lib/cards';
import type { Mode, Phase, SharedProps } from '../../types';

interface RoomListing {
    code: string;
    phase: Phase;
    mode: Mode;
    targetScore: number;
    roundNumber: number;
    players: { name: string; score: number; isBot: boolean }[];
    waiting: number;
    startsInMs: number | null;
}

function status(room: RoomListing): string {
    if (room.phase === 'LOBBY' && room.startsInMs !== null) return 'Quick match, starting soon';
    if (room.phase === 'LOBBY') return 'Open lobby';
    if (room.phase === 'GAME_OVER') return 'Game finished';
    return `Round ${room.roundNumber}`;
}

function summary(room: RoomListing): string {
    const players = room.players.map((player) => `${player.name} ${player.score}`).join(' · ') || 'No players';

    return room.waiting > 0 ? `${players} · ${room.waiting} waiting` : players;
}

export default function Index({ rooms, yourRooms }: { rooms: RoomListing[]; yourRooms: RoomListing[] }) {
    const { auth, errors } = usePage<SharedProps>().props;
    const [options, setOptions] = useState<RoomOptions>(DEFAULT_OPTIONS);
    const [creating, setCreating] = useState(false);
    const [matching, setMatching] = useState(false);
    const [code, setCode] = useState('');

    const quickMatch = () =>
        router.post('/quick-match', {}, { onStart: () => setMatching(true), onFinish: () => setMatching(false) });

    const create = () =>
        router.post('/rooms', { ...options }, { onStart: () => setCreating(true), onFinish: () => setCreating(false) });

    const join = (roomCode: string) => router.post(`/rooms/${roomCode}/seat`);

    return (
        <Layout title="Lobby">
            <section className="panel" id="connectView">
                <h2>Join a game, {auth.user?.name}</h2>
                <details className="warmup">
                    <summary>Try a practice hand</summary>
                    <PracticeHand />
                </details>
                {yourRooms.length > 0 && (
                    <section className="social-card your-games">
                        <h3>Your games</h3>
                        <div className="active-games">
                            {yourRooms.map((room) => (
                                <article key={room.code} className="game-listing">
                                    <div>
                                        <strong>{room.code}</strong>
                                        <span>
                                            {status(room)} · {formatMode(room.mode)} · {room.targetScore}
                                        </span>
                                        <small>{summary(room)}</small>
                                    </div>
                                    <div>
                                        <Link as="button" className="primary" href={`/rooms/${room.code}`}>
                                            Rejoin
                                        </Link>
                                    </div>
                                </article>
                            ))}
                        </div>
                    </section>
                )}
                <div className="quick-match">
                    <div className="match-art" aria-hidden="true">
                        {['CLASSIC_FREEZE', 'CLASSIC_7', 'CLASSIC_SECOND_CHANCE'].map((rule) => (
                            <img key={rule} src={CARD_ART[rule]} alt="" />
                        ))}
                    </div>
                    <div>
                        <strong>Quick match</strong>
                        <p>Join a public game that’s about to start. Bots fill the empty seats after 30 seconds.</p>
                    </div>
                    <button className="primary" type="button" disabled={matching} onClick={quickMatch}>
                        {matching ? 'Finding a table…' : 'Play now'}
                    </button>
                </div>
                <div className="row join-code">
                    <label htmlFor="roomCode">Have a room code?</label>
                    <input
                        id="roomCode"
                        maxLength={6}
                        placeholder="CODE"
                        value={code}
                        onChange={(event) => setCode(event.target.value.toUpperCase())}
                    />
                    <Link as="button" href={`/rooms/${code}`} disabled={code.length !== 6}>
                        Open room
                    </Link>
                </div>

                <div className="row offline-play">
                    <span>
                        <strong>Play offline</strong> against bots, or pass this device around. No connection needed.
                    </span>
                    {/* A full page load, so the service worker can serve the saved copy when offline. */}
                    <button type="button" onClick={() => window.location.assign('/play')}>
                        Play offline
                    </button>
                </div>

                <div className="social-grid lobby-grid">
                    <section className="social-card">
                        <h3>New table</h3>
                        <ModeOptions options={options} onChange={setOptions} errors={errors} />
                        {errors.mode && <p className="error">{errors.mode}</p>}
                        <button className="primary" type="button" disabled={creating} onClick={create}>
                            {creating ? 'Creating…' : 'Create room'}
                        </button>
                    </section>

                    <section className="social-card games-card">
                        <h3>Public games</h3>
                        <div className="active-games">
                            {rooms.map((room) => (
                                <article key={room.code} className="game-listing">
                                    <div>
                                        <strong>{room.code}</strong>
                                        <span>
                                            {status(room)} · {formatMode(room.mode)} · {room.targetScore}
                                        </span>
                                        <small>{summary(room)}</small>
                                    </div>
                                    <div>
                                        {room.phase === 'LOBBY' && room.players.length < 6 ? (
                                            <button type="button" onClick={() => join(room.code)}>
                                                Join
                                            </button>
                                        ) : (
                                            <Link as="button" className="primary" href={`/rooms/${room.code}`}>
                                                Watch
                                            </Link>
                                        )}
                                    </div>
                                </article>
                            ))}
                            {rooms.length === 0 && (
                                <div className="account-empty">No public games right now. Start a quick match!</div>
                            )}
                        </div>
                    </section>
                </div>

                <Notifications />
                <InstallCard />
            </section>
        </Layout>
    );
}
