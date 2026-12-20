import { Link, router, usePage } from '@inertiajs/react';
import { useEchoPresence } from '@laravel/echo-react';
import { useCallback, useEffect, useRef, useState } from 'react';

import Layout from '../../components/Layout';
import ModeOptions, { type RoomOptions } from '../../components/ModeOptions';
import {
    Controls,
    GameTable,
    type Move,
    Scoreboard,
    type TileReaction,
    useTableEffects,
    useTableKeys,
} from '../../components/Table';
import { type Voice, VoiceDock, VoiceTag, useVoice } from '../../components/VoiceChat';
import { formatMode } from '../../lib/cards';
import { send } from '../../lib/http';
import { playReaction } from '../../lib/sound';
import type { RoomView, SharedProps } from '../../types';

const HEARTBEAT_MS = 15_000;
const EMOTES = ['👍', '👏', '😂', '😮', '😬', '😭', '😡', '🔥', '🍀', '🎉', '🤞', '👋'];
type Payload = NonNullable<NonNullable<Parameters<typeof router.visit>[1]>['data']>;
type Visit = (method: 'post' | 'put' | 'delete', url: string, data?: Payload, onSuccess?: () => void) => void;

interface Reaction {
    userId: string;
    name: string;
    emote: string;
}

const REACTION_SHOWN_MS = 3000;

type FriendSummary = { id: string; name: string };

const isUser = (id: string) => /^\d+$/.test(id);

export default function Show({
    code,
    game,
    friends,
    friendsInVoice,
}: {
    code: string;
    game: RoomView;
    friends: FriendSummary[];
    friendsInVoice: string[];
}) {
    const { errors } = usePage<SharedProps>().props;
    const { snapshot: snap, you, names } = game;
    const name = useCallback((id: string) => (id === you ? 'You' : (names[id] ?? 'Player')), [names, you]);

    const [busy, setBusy] = useState(false);
    const [online, setOnline] = useState<Set<string>>(new Set());
    const [reactions, setReactions] = useState<Record<string, TileReaction>>({});
    const [lastReaction, setLastReaction] = useState('');
    const [scoreboardOpen, setScoreboardOpen] = useState(false);
    const [deadline, setDeadline] = useState<number | null>(null);
    const [now, setNow] = useState(() => Date.now());

    const effects = useTableEffects(game, name);
    const voice = useVoice(code, you, friends, friendsInVoice);

    const [panel, setPanel] = useState<'voice' | 'reactions' | null>(null);
    useEffect(() => {
        if (voice.state.message || voice.state.audioBlocked) setPanel('voice');
    }, [voice.state.message, voice.state.audioBlocked]);

    const { channel } = useEchoPresence<Reaction>(`rooms.${code}`, 'reaction', ({ userId, name: who, emote }) => {
        const id = Date.now() + Math.random();
        setReactions((current) => ({ ...current, [userId]: { id, emote } }));
        setTimeout(
            () =>
                setReactions((current) => {
                    if (current[userId]?.id !== id) return current;
                    const { [userId]: _, ...rest } = current;
                    return rest;
                }),
            REACTION_SHOWN_MS,
        );
        setLastReaction(`${who} reacted ${emote}`);
        playReaction();
    });

    useEffect(() => {
        type Member = { id: string };
        channel()
            ?.here((members: Member[]) => setOnline(new Set(members.map((member) => member.id))))
            .joining((member: Member) => setOnline((current) => new Set(current).add(member.id)))
            .leaving((member: Member) =>
                setOnline((current) => {
                    const next = new Set(current);
                    next.delete(member.id);
                    return next;
                }),
            );
    }, [channel]);

    useEffect(() => {
        const beat = () => void send(`/rooms/${code}/presence`, 'PUT', {}).catch(() => undefined);
        const onVisible = () => document.visibilityState === 'visible' && beat();
        beat();
        const timer = setInterval(beat, HEARTBEAT_MS);
        document.addEventListener('visibilitychange', onVisible);
        return () => {
            clearInterval(timer);
            document.removeEventListener('visibilitychange', onVisible);
        };
    }, [code]);

    // The clock only ticks while a deadline runs, so it restarts from the current time rather than from when it last stopped.
    useEffect(() => {
        const at = Date.now();
        setNow(at);
        setDeadline(game.deadlineInMs === null ? null : at + game.deadlineInMs);
    }, [game.version, game.deadlineInMs]);

    useEffect(() => {
        if (deadline === null) return;
        const timer = setInterval(() => setNow(Date.now()), 250);
        return () => clearInterval(timer);
    }, [deadline]);

    const visit = useCallback(
        (method: 'post' | 'put' | 'delete', url: string, data: Payload = {}, onSuccess?: () => void) =>
            router.visit(url, {
                method,
                data,
                only: ['game'],
                preserveScroll: true,
                preserveState: true,
                onStart: () => setBusy(true),
                onFinish: () => setBusy(false),
                onSuccess,
            }),
        [],
    );

    const play = useCallback((move: Move) => visit('post', `/rooms/${code}/moves`, move), [code, visit]);
    const nextRound = useCallback(() => visit('put', `/rooms/${code}/game`), [code, visit]);
    const seated = game.role === 'player';
    useTableKeys(game, { busy: busy || scoreboardOpen, seated, play, onNextRound: nextRound });

    const react = (emote: string) => send(`/rooms/${code}/reactions`, 'POST', { emote });

    const isOffline = (id: string) =>
        online.size > 0 && !online.has(id) && !snap.players.find((player) => player.id === id)?.isBot;
    const secondsLeft = deadline === null ? null : Math.max(0, Math.ceil((deadline - now) / 1000));
    const badge = (
        <>
            <button
                className={snap.phase === 'LOBBY' ? 'room-badge' : 'room-badge scoreboard-button'}
                type="button"
                onClick={() => setScoreboardOpen(true)}
            >
                {snap.phase === 'LOBBY' ? `room ${code}` : 'Scoreboard'}
            </button>
            {game.role === 'player' && snap.phase !== 'LOBBY' && snap.phase !== 'GAME_OVER' && (
                <button
                    type="button"
                    className="leave-table"
                    disabled={busy}
                    onClick={() =>
                        confirm('Leave this game? A bot will finish it for you.') &&
                        visit('delete', `/rooms/${code}/seat`)
                    }
                >
                    Leave game
                </button>
            )}
        </>
    );

    return (
        <Layout title={`Room ${code}`} inRoom actions={badge}>
            {snap.phase === 'LOBBY' ? (
                <Lobby
                    code={code}
                    game={game}
                    friends={friends}
                    name={name}
                    online={online}
                    reactions={reactions}
                    voice={voice}
                    busy={busy}
                    visit={visit}
                />
            ) : (
                <section id="gameView">
                    {game.role !== 'player' && (
                        <div className="spectator-bar">
                            <strong>{game.botPlaysForYou ? 'A bot is playing your seat' : 'Watching live'}</strong>
                            {game.botPlaysForYou ? (
                                <button
                                    className="primary"
                                    type="button"
                                    disabled={busy}
                                    onClick={() => visit('post', `/rooms/${code}/seat`)}
                                >
                                    Take my seat back
                                </button>
                            ) : game.role === 'waiting' ? (
                                <>
                                    <span>
                                        You’re on the waiting list ({game.waitlist.indexOf(you) + 1} of{' '}
                                        {game.waitlist.length}).
                                    </span>
                                    <button
                                        type="button"
                                        disabled={busy}
                                        onClick={() => visit('delete', `/rooms/${code}/seat`)}
                                    >
                                        Leave waiting list
                                    </button>
                                </>
                            ) : (
                                <>
                                    <span>{game.waitlist.length} waiting for the next game.</span>
                                    <button
                                        className="primary"
                                        type="button"
                                        disabled={busy}
                                        onClick={() => visit('post', `/rooms/${code}/seat`)}
                                    >
                                        Join next game
                                    </button>
                                </>
                            )}
                        </div>
                    )}

                    <GameTable
                        game={game}
                        name={name}
                        busy={busy}
                        play={play}
                        effects={effects}
                        seated={seated}
                        secondsLeft={secondsLeft}
                        reactions={reactions}
                        tags={(id) => (
                            <>
                                <VoiceTag voice={voice} id={id} you={you} />
                                {isOffline(id) && <span className="muted"> · offline</span>}
                            </>
                        )}
                    />
                </section>
            )}

            {(errors.move ?? errors.invitation) && <div id="statusBar">{errors.move ?? errors.invitation}</div>}

            <div className={snap.phase === 'LOBBY' ? 'room-tools' : 'table-dock'}>
                <VoiceDock
                    voice={voice}
                    friends={friends}
                    open={panel === 'voice'}
                    setOpen={(open) => setPanel(open ? 'voice' : null)}
                />
                {snap.phase !== 'LOBBY' && (
                    <>
                        <Controls
                            game={game}
                            name={name}
                            busy={busy}
                            play={play}
                            seated={seated}
                            onNextRound={nextRound}
                            gameOver={
                                game.isHost
                                    ? {
                                          playAgain: () => visit('post', `/rooms/${code}/game`),
                                          leave: () => visit('delete', `/rooms/${code}/game`),
                                          leaveLabel: 'Back to lobby',
                                      }
                                    : undefined
                            }
                        />
                        {/* Plain text: it takes the action buttons' place, so a tap meant for Hit must not open anything. */}
                        <p className="round-summary">Round {snap.roundNumber}</p>
                    </>
                )}
                {snap.players.some((player) => player.id === you) && (
                    <ReactionPicker
                        onReact={react}
                        open={panel === 'reactions'}
                        setOpen={(open) => setPanel(open ? 'reactions' : null)}
                    />
                )}
            </div>
            <p className="sr-only" aria-live="polite">
                {lastReaction}
            </p>

            {scoreboardOpen && (
                <Scoreboard
                    title={`Room ${code}`}
                    snap={snap}
                    name={name}
                    profile={(id) => (isUser(id) ? `/players/${id}` : null)}
                    onClose={() => setScoreboardOpen(false)}
                />
            )}
        </Layout>
    );
}

interface LobbyProps {
    code: string;
    game: RoomView;
    friends: FriendSummary[];
    name: (id: string) => string;
    online: Set<string>;
    reactions: Record<string, TileReaction>;
    voice: Voice;
    busy: boolean;
    visit: Visit;
}

function Lobby({ code, game, friends, name, online, reactions, voice, busy, visit }: LobbyProps) {
    const { errors } = usePage<SharedProps>().props;
    const snap = game.snapshot;
    const config = snap.config;
    const [options, setOptions] = useState<RoomOptions>(() => ({
        mode: config.mode,
        target_score: config.targetScore,
        straight_mode: config.variantRules.straightBonus,
        brutal_mode: config.variantRules.brutalModifierTargeting,
        allow_negative_scores: config.variantRules.allowNegativeScores,
        open7_penalty: config.variantRules.open7Penalty,
        public: game.isPublic,
    }));
    const secondsToStart = useCountdown(game.startsInMs, game.version);

    const start = () =>
        visit('put', `/rooms/${code}/settings`, { ...options }, () => visit('post', `/rooms/${code}/game`));

    // Visibility applies right away so the room shows up in (or leaves) the public list; the rest waits for Start.
    const changeOptions = (next: RoomOptions) => {
        setOptions(next);
        if (next.public !== options.public) visit('put', `/rooms/${code}/settings`, { ...next });
    };

    return (
        <section className="panel" id="lobbyView">
            <h2>
                Lobby <span className="code">· code {code}</span>
            </h2>
            {secondsToStart !== null && (
                <p className="countdown-note">
                    Quick match starts in {secondsToStart}s. Bots will fill any empty seats.
                </p>
            )}
            <ul id="lobbyPlayers">
                {snap.players.map((player) => (
                    <li key={player.id}>
                        {isUser(player.id) && player.id !== game.you ? (
                            <Link className="player-link" href={`/players/${player.id}`}>
                                {name(player.id)}
                            </Link>
                        ) : (
                            name(player.id)
                        )}
                        {player.isBot && (
                            <>
                                {' '}
                                <span className="bot-tag">BOT</span>
                            </>
                        )}
                        {player.id === snap.hostPlayerId && ' 👑'}
                        <VoiceTag voice={voice} id={player.id} you={game.you} />
                        {reactions[player.id] && (
                            <span key={reactions[player.id].id} className="lobby-reaction" aria-hidden="true">
                                {reactions[player.id].emote}
                            </span>
                        )}
                        {!player.isBot && online.size > 0 && !online.has(player.id) && (
                            <span className="muted"> · offline</span>
                        )}
                        {game.isHost && player.isBot && (
                            <button
                                className="remove-bot"
                                type="button"
                                disabled={busy}
                                aria-label={`Remove ${name(player.id)}`}
                                onClick={() => visit('delete', `/rooms/${code}/bots/${player.id}`)}
                            >
                                Remove
                            </button>
                        )}
                    </li>
                ))}
            </ul>

            {game.isHost ? (
                <div id="hostControls">
                    <div className="bot-controls">
                        <button
                            type="button"
                            disabled={busy || snap.players.length >= 6}
                            onClick={() => visit('post', `/rooms/${code}/bots`)}
                        >
                            ＋ Add bot
                        </button>
                        <small>Bots usually play safe, with occasional risks. Up to 6 players total.</small>
                    </div>
                    <ModeOptions options={options} onChange={changeOptions} errors={errors} />
                    <button
                        className="primary"
                        type="button"
                        disabled={busy || snap.players.length < 2}
                        onClick={start}
                    >
                        Start game
                    </button>
                </div>
            ) : (
                <p className="muted">
                    {formatMode(config.mode)} to {config.targetScore} · waiting for the host to start the game…
                </p>
            )}

            {game.role !== 'spectator' && <Invite code={code} friends={friends} busy={busy} visit={visit} />}

            <div className="row">
                {game.role === 'player' ? (
                    <button type="button" disabled={busy} onClick={() => visit('delete', `/rooms/${code}/seat`)}>
                        Leave room
                    </button>
                ) : (
                    <button
                        className="primary"
                        type="button"
                        disabled={busy || snap.players.length >= 6}
                        onClick={() => visit('post', `/rooms/${code}/seat`)}
                    >
                        Take a seat
                    </button>
                )}
            </div>
        </section>
    );
}

function useCountdown(ms: number | null, version: number): number | null {
    const [deadline, setDeadline] = useState<number | null>(null);
    const [now, setNow] = useState(() => Date.now());

    useEffect(() => {
        const at = Date.now();
        setNow(at);
        setDeadline(ms === null ? null : at + ms);
    }, [ms, version]);
    useEffect(() => {
        if (deadline === null) return;
        const timer = setInterval(() => setNow(Date.now()), 500);
        return () => clearInterval(timer);
    }, [deadline]);

    return deadline === null ? null : Math.max(0, Math.ceil((deadline - now) / 1000));
}

function Invite({
    code,
    friends,
    busy,
    visit,
}: {
    code: string;
    friends: FriendSummary[];
    busy: boolean;
    visit: Visit;
}) {
    const [copied, setCopied] = useState(false);
    const invite = (friendId?: string) =>
        visit('post', `/rooms/${code}/invitations`, friendId ? { friend_id: friendId } : {});

    const share = async () => {
        const url = `${window.location.origin}/rooms/${code}`;
        if (navigator.share) {
            await navigator.share({ title: 'Play Open7 with me', url }).catch(() => undefined);
            return;
        }
        await navigator.clipboard.writeText(url);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    };

    return (
        <div className="invite-panel">
            <h3>Invite players</h3>
            <div className="row">
                <button type="button" onClick={() => void share()}>
                    {copied ? 'Link copied!' : 'Share invite link'}
                </button>
                {friends.length > 1 && (
                    <button type="button" disabled={busy} onClick={() => invite()}>
                        Invite all friends
                    </button>
                )}
            </div>
            {friends.length > 0 ? (
                <ul className="chip-list">
                    {friends.map((friend) => (
                        <li key={friend.id}>
                            <button type="button" disabled={busy} onClick={() => invite(friend.id)}>
                                ＋ {friend.name}
                            </button>
                        </li>
                    ))}
                </ul>
            ) : (
                <p className="muted">
                    <Link href="/friends">Add friends</Link> to invite them with a notification.
                </p>
            )}
        </div>
    );
}

// Matches the server's throttle on reactions: a burst of three, then one every two seconds.
const REACTION_BURST = 3;
const REACTION_REFILL_MS = 2000;

/** A small button that opens the emotes; reactions themselves show on the players' tiles. */
function ReactionPicker({
    onReact,
    open,
    setOpen,
}: {
    onReact: (emote: string) => Promise<Response>;
    open: boolean;
    setOpen: (open: boolean) => void;
}) {
    const bucket = useRef({ tokens: REACTION_BURST, at: 0 });
    const toggle = useRef<HTMLButtonElement>(null);
    const [cooldown, setCooldown] = useState<{ until: number; ms: number } | null>(null);

    useEffect(() => {
        if (!cooldown) return;
        const timer = setTimeout(() => setCooldown(null), cooldown.until - Date.now());
        return () => clearTimeout(timer);
    }, [cooldown]);

    const coolDown = (ms: number) => setCooldown({ until: Date.now() + ms, ms });

    const react = async (emote: string) => {
        const now = Date.now();
        const state = bucket.current;
        state.tokens = Math.min(REACTION_BURST, state.tokens + (now - state.at) / REACTION_REFILL_MS);
        state.at = now;
        if (state.tokens < 1) return;

        state.tokens -= 1;
        if (state.tokens < 1) coolDown((1 - state.tokens) * REACTION_REFILL_MS);

        setOpen(false);
        toggle.current?.focus({ preventScroll: true });
        const response = await onReact(emote).catch(() => null);
        if (response?.status === 429) {
            const seconds = Number(response.headers.get('Retry-After')) || REACTION_REFILL_MS / 1000;
            state.tokens = 0;
            state.at = Date.now();
            coolDown(seconds * 1000);
        }
    };

    return (
        <div className="reaction-picker">
            {open && (
                <div className={`reaction-grid ${cooldown ? 'cooling' : ''}`} role="group" aria-label="Reactions">
                    {EMOTES.map((emote) => (
                        <button
                            key={emote}
                            className="reaction"
                            type="button"
                            disabled={cooldown !== null}
                            onClick={() => void react(emote)}
                        >
                            {emote}
                        </button>
                    ))}
                    {cooldown && (
                        <span
                            key={cooldown.until}
                            className="reaction-cooldown"
                            role="status"
                            aria-label="Reactions cooling down"
                            style={{ animationDuration: `${cooldown.ms}ms` }}
                        />
                    )}
                </div>
            )}
            <button
                ref={toggle}
                className="reaction-toggle"
                type="button"
                aria-expanded={open}
                aria-label={open ? 'Hide reactions' : 'React'}
                onClick={() => setOpen(!open)}
            >
                {open ? '×' : '😀'}
            </button>
        </div>
    );
}
