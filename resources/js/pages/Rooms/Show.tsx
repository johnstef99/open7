import { Link, router, usePage } from '@inertiajs/react';
import { useEchoPresence } from '@laravel/echo-react';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import CardView from '../../components/CardView';
import Layout from '../../components/Layout';
import ModeOptions, { type RoomOptions } from '../../components/ModeOptions';
import { type Voice, VoiceDock, VoiceTag, useVoice } from '../../components/VoiceChat';
import { formatMode, ruleLabel } from '../../lib/cards';
import { send } from '../../lib/http';
import { captureTable, playCardMotions, playOutcome, playShuffle, throwActionCard } from '../../lib/motion';
import { playEventSound, playReaction, playYourTurn } from '../../lib/sound';
import type { GameEvent, PublicPlayer, RoomView, SharedProps, Snapshot, TurnStatus } from '../../types';

const HEARTBEAT_MS = 15_000;
const EMOTES = ['👍', '👏', '😂', '😮', '😬', '😭', '😡', '🔥', '🍀', '🎉', '🤞', '👋'];
const STATUS_LABELS: Record<TurnStatus, string> = {
    PLAYING: '',
    STAYED: 'stayed',
    FROZEN: 'frozen',
    BUSTED: 'busted',
    OPEN_7: 'open 7!',
};

type Payload = NonNullable<NonNullable<Parameters<typeof router.visit>[1]>['data']>;
type Visit = (method: 'post' | 'put' | 'delete', url: string, data?: Payload, onSuccess?: () => void) => void;

type Move =
    | { kind: 'hit' | 'stay' }
    | { kind: 'target'; player_id: string }
    | { kind: 'card'; card_id: number }
    | { kind: 'reward'; reward: 'plus15' | 'minus15'; player_id?: string };

interface Reaction {
    userId: string;
    name: string;
    emote: string;
}

/** A reaction showing on someone's tile; the id restarts its animation when they react again. */
interface TileReaction {
    id: number;
    emote: string;
}

const REACTION_SHOWN_MS = 3000;

interface Banner {
    text: string;
    tone: string;
}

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
    const [banner, setBanner] = useState<Banner | null>(null);
    const [feedback, setFeedback] = useState<Record<string, { label: string; kind: string }>>({});
    const [scoreboardOpen, setScoreboardOpen] = useState(false);
    const [deadline, setDeadline] = useState<number | null>(null);
    const [now, setNow] = useState(() => Date.now());

    const lastVersion = useRef(game.version);
    const motionVersion = useRef(game.version);
    const tableShots = useRef<ReturnType<typeof captureTable>>(new Map());
    const previousPending = useRef(snap.pendingInteraction);
    const wasMyDecision = useRef(false);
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

    // Runs before paint, while the previous capture still knows where each card used to be.
    useLayoutEffect(() => {
        const before = tableShots.current;
        tableShots.current = captureTable();
        if (game.version > motionVersion.current) {
            motionVersion.current = game.version;
            playCardMotions(game.events, previousPending.current, before, name);
        }
        previousPending.current = snap.pendingInteraction;
    }, [game.version, game.events, snap.pendingInteraction, name]);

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

    const showBanner = useCallback((text: string, tone = '') => setBanner({ text, tone }), []);
    useEffect(() => {
        if (!banner) return;
        const timer = setTimeout(() => setBanner(null), 2100);
        return () => clearTimeout(timer);
    }, [banner]);

    const pop = useCallback((playerId: string, label: string, kind = 'good') => {
        setFeedback((current) => ({ ...current, [playerId]: { label, kind } }));
        setTimeout(
            () =>
                setFeedback((current) => {
                    const { [playerId]: _, ...rest } = current;
                    return rest;
                }),
            1800,
        );
    }, []);

    useEffect(() => {
        if (game.version <= lastVersion.current) return;
        lastVersion.current = game.version;
        game.events.forEach((event) => animate(event, snap, name, showBanner, pop));
    }, [game.version, game.events, snap, name, showBanner, pop]);

    const myDecision = snap.phase === 'WAITING_FOR_DECISION' && game.legalMoves.canHit;
    const canStartNextRound = snap.phase === 'ROUND_SCORING' && !snap.pendingInteraction && game.role === 'player';
    useEffect(() => {
        if (myDecision && !wasMyDecision.current) playYourTurn();
        wasMyDecision.current = myDecision;
    }, [myDecision]);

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

    const react = (emote: string) => send(`/rooms/${code}/reactions`, 'POST', { emote });

    useEffect(() => {
        const onKey = (event: KeyboardEvent) => {
            if (event.repeat || event.ctrlKey || event.metaKey || event.altKey || busy) return;
            if (event.target instanceof Element && event.target.closest('input, textarea, select')) return;
            if (myDecision && event.key === 'ArrowLeft') play({ kind: 'hit' });
            if (myDecision && event.key === 'ArrowRight' && game.legalMoves.canStay) play({ kind: 'stay' });
            if (canStartNextRound && event.key === 'ArrowLeft') visit('put', `/rooms/${code}/game`);
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [busy, myDecision, canStartNextRound, game.legalMoves.canStay, play, visit, code]);

    const awaiting = awaitingPlayer(snap);
    const pickingPlayer =
        snap.pendingInteraction?.kind === 'ACTION' &&
        snap.pendingInteraction.awaitingPlayerId === you &&
        !game.legalMoves.pendingAction?.validCardIds;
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

                    {banner && (
                        <div id="bigBanner" className={banner.tone}>
                            <div className="inner">{banner.text}</div>
                        </div>
                    )}

                    <div id="table">
                        <div id="opponents">
                            {snap.players
                                .filter((player) => player.id !== you)
                                .map((player) => (
                                    <PlayerArea
                                        key={player.id}
                                        player={player}
                                        game={game}
                                        name={name}
                                        online={online}
                                        feedback={feedback[player.id]}
                                        reaction={reactions[player.id]}
                                        voice={voice}
                                        play={play}
                                        busy={busy}
                                    />
                                ))}
                        </div>

                        <div id="centerRow">
                            <div className="pile">
                                <button
                                    id="drawPile"
                                    className="card back"
                                    type="button"
                                    aria-label="Draw a card"
                                    disabled={!myDecision || busy}
                                    onClick={() => play({ kind: 'hit' })}
                                />
                                <span>deck {snap.cardsRemainingInDeck}</span>
                            </div>
                            <div id="turnInfo" role="status" aria-live="polite">
                                <TurnInfo snap={snap} name={name} you={you} />
                                {awaiting && secondsLeft !== null && <small className="muted"> · {secondsLeft}s</small>}
                                {pickingPlayer && <small className="pick-hint">Choose a highlighted player</small>}
                            </div>
                            <div className="pile">
                                <div className="card discardghost"></div>
                                <span>discard {snap.discardPileCount}</span>
                            </div>
                        </div>

                        {game.role === 'player' ? (
                            <PlayerArea
                                mine
                                player={snap.players.find((player) => player.id === you)!}
                                game={game}
                                name={name}
                                online={online}
                                feedback={feedback[you]}
                                reaction={reactions[you]}
                                voice={voice}
                                play={play}
                                busy={busy}
                            />
                        ) : (
                            <div id="myArea">
                                <div className="spectator-table-note">
                                    You’re watching this table. All cards and scores update live.
                                </div>
                            </div>
                        )}
                    </div>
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
                        <Controls code={code} game={game} name={name} busy={busy} play={play} visit={visit} />
                        {/* Plain text: it takes the action buttons' place, so a tap meant for Hit must not open anything. */}
                        <p className="round-summary">Round {snap.roundNumber} · Scores</p>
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
                <Scoreboard code={code} snap={snap} name={name} onClose={() => setScoreboardOpen(false)} />
            )}
        </Layout>
    );
}

function awaitingPlayer(snap: Snapshot): string | null {
    const pending = snap.pendingInteraction;
    if (pending?.kind === 'ACTION' || pending?.kind === 'OPEN_7_REWARD') return pending.awaitingPlayerId;
    return snap.phase === 'WAITING_FOR_DECISION' ? snap.currentPlayerId : null;
}

function animate(
    event: GameEvent,
    snap: Snapshot,
    name: (id: string) => string,
    showBanner: (text: string, tone?: string) => void,
    pop: (playerId: string, label: string, kind?: string) => void,
) {
    playEventSound(event);
    const playerId = typeof event.playerId === 'string' ? event.playerId : '';

    if (event.type === 'PLAYER_BUSTED' || event.type === 'OPEN_7_ACHIEVED' || event.type === 'GAME_ENDED') {
        const id = event.type === 'GAME_ENDED' ? String(event.winnerPlayerId) : playerId;
        const seat = document.querySelector<HTMLElement>(`#table [data-player-id="${CSS.escape(id)}"]`);
        playOutcome(seat ?? document.getElementById('centerRow'), event.type);
    }

    switch (event.type) {
        case 'CARD_DRAWN':
            if (event.reshuffled === true) playShuffle();
            return;
        case 'BOT_TOOK_OVER':
            return showBanner(`${name(playerId)} left — a bot is playing for them`);
        case 'PLAYER_RETURNED':
            return pop(playerId, '👋 Back!');
        case 'HOST_CHANGED':
            return pop(playerId, '👑 New host');
        case 'PLAYER_STAYED':
            return pop(playerId, '✓ Banked');
        case 'PLAYER_FROZEN':
            return pop(playerId, '❄ Frozen', 'ice');
        case 'ROUND_SCORE_APPLIED': {
            const score = Number(event.roundScore);
            return pop(playerId, `${score >= 0 ? '+' : ''}${score} pts`);
        }
        case 'PLAYER_BUSTED':
            pop(playerId, 'Busted!', 'bad');
            return showBanner(`${name(playerId)} BUSTED`);
        case 'SECOND_CHANCE_USED':
            return pop(playerId, '🛡 Second Chance', 'ice');
        case 'SECOND_CHANCE_PASSED':
            if (event.toPlayerId === null) showBanner('SECOND CHANCE DISCARDED — no active player available');
            return;
        case 'OPEN_7_ACHIEVED':
            return showBanner(`OPEN 7 — ${name(playerId)}!`, 'good open7-banner');
        case 'ROUND_ENDED':
            return showBanner(`Round ${snap.roundNumber} over`);
        case 'GAME_ENDED':
            return showBanner(
                `🏆 ${does(name(typeof event.winnerPlayerId === 'string' ? event.winnerPlayerId : ''), 'wins')}!`,
                'good',
            );
    }
}

/** "Ana wins", but "You win". */
function does(who: string, verb: string): string {
    return `${who} ${who === 'You' ? verb.replace(/s$/, '') : verb}`;
}

function TurnInfo({ snap, name, you }: { snap: Snapshot; name: (id: string) => string; you: string }) {
    const pending = snap.pendingInteraction;

    if (snap.phase === 'GAME_OVER')
        return <>{snap.winnerPlayerId ? `🏆 ${does(name(snap.winnerPlayerId), 'wins')} the game!` : 'Game over'}</>;
    if (snap.phase === 'ROUND_SCORING' && !pending)
        return <>Round {snap.roundNumber} complete — review the final cards</>;
    if (pending?.kind === 'FORCED_DRAW') {
        return (
            <>
                Forced draw on {name(pending.targetPlayerId)} — {pending.cardsRemaining} to go
            </>
        );
    }
    if (pending?.kind === 'OPEN_7_REWARD') return <>{does(name(pending.playerId), 'chooses')} an Open 7 reward</>;
    if (pending?.kind === 'ACTION') {
        const category =
            pending.ruleId.includes('MINUS_') || pending.ruleId === 'VENGEANCE_DIV2' ? 'MODIFIER' : 'ACTION';
        const deck = pending.ruleId.startsWith('CLASSIC_') ? 'CLASSIC' : 'VENGEANCE';
        return (
            <>
                <CardView
                    card={{ id: pending.sourceCardId, ruleId: pending.ruleId, category, sourceDeck: deck }}
                    className="pending-card-preview"
                />
                <span>
                    {name(pending.awaitingPlayerId)} {pending.awaitingPlayerId === you ? 'play' : 'plays'}{' '}
                    {ruleLabel(pending.ruleId)}
                </span>
            </>
        );
    }
    if (snap.currentPlayerId) {
        return (
            <>{snap.currentPlayerId === you ? 'Your turn — feeling lucky?' : `${name(snap.currentPlayerId)}’s turn`}</>
        );
    }
    return null;
}

interface PlayerAreaProps {
    player: PublicPlayer;
    game: RoomView;
    name: (id: string) => string;
    online: Set<string>;
    feedback?: { label: string; kind: string };
    reaction?: TileReaction;
    voice: Voice;
    play: (move: Move) => void;
    busy: boolean;
    mine?: boolean;
}

function PlayerArea({
    player,
    game,
    name,
    online,
    feedback,
    reaction,
    voice,
    play,
    busy,
    mine = false,
}: PlayerAreaProps) {
    const snap = game.snapshot;
    const pending = snap.pendingInteraction;
    const selectableCards = new Set(game.legalMoves.pendingAction?.validCardIds ?? []);
    const choosingPlayer =
        pending?.kind === 'ACTION' &&
        pending.awaitingPlayerId === game.you &&
        !game.legalMoves.pendingAction?.validCardIds &&
        pending.validTargetIds.includes(player.id);
    const straight = new Set(player.straightCardIds.length >= 5 ? player.straightCardIds : []);
    const offline = !player.isBot && online.size > 0 && !online.has(player.id);

    const classes = [
        !mine && 'opponent',
        !mine && player.id === snap.currentPlayerId && 'current',
        player.roundStatus === 'BUSTED' && 'busted',
        mine && snap.phase === 'WAITING_FOR_DECISION' && game.legalMoves.canHit && 'your-turn',
        choosingPlayer && 'player-target',
    ]
        .filter(Boolean)
        .join(' ');

    const choose = () => {
        if (busy) return;
        throwActionCard(player.id);
        play({ kind: 'target', player_id: player.id });
    };
    const numbers = Math.min(7, player.tableau.filter((card) => card.category === 'NUMBER').length);

    return (
        <div
            id={mine ? 'myArea' : undefined}
            className={classes}
            data-player-id={player.id}
            role={choosingPlayer ? 'button' : undefined}
            tabIndex={choosingPlayer ? 0 : undefined}
            aria-label={
                choosingPlayer && pending?.kind === 'ACTION'
                    ? `Play ${ruleLabel(pending.ruleId)} on ${name(player.id)}`
                    : undefined
            }
            onClick={choosingPlayer ? choose : undefined}
            onKeyDown={(event) => {
                if (choosingPlayer && (event.key === 'Enter' || event.key === ' ')) {
                    event.preventDefault();
                    choose();
                }
            }}
            style={{ position: 'relative' }}
        >
            {reaction && (
                <span key={reaction.id} className="tile-reaction" aria-hidden="true">
                    {reaction.emote}
                </span>
            )}
            <div className="who">
                <span className="nm">
                    {name(player.id)}
                    {player.isBot && (
                        <>
                            {' '}
                            <span className="bot-tag">BOT</span>
                        </>
                    )}
                    <VoiceTag voice={voice} id={player.id} you={game.you} />
                    {offline && <span className="muted"> · offline</span>}{' '}
                    {player.roundStatus !== 'PLAYING' && (
                        <span className={`status-tag ${player.roundStatus}`}>{STATUS_LABELS[player.roundStatus]}</span>
                    )}
                </span>
                {straight.size > 0 && <span className="straight-tag">STRAIGHT +10</span>}
                <span className="sc">
                    {player.totalScore}
                    {mine && ' pts'}
                </span>
            </div>
            <div
                className={mine ? 'cards' : 'cards fan'}
                style={
                    mine
                        ? undefined
                        : ({
                              '--fan-slots': Math.max(1, Math.min(player.tableau.length - 1, 6)),
                          } as React.CSSProperties)
                }
            >
                {player.tableau.map((card) => (
                    <CardView
                        key={card.id}
                        card={card}
                        small={!mine}
                        className={straight.has(card.id) ? 'straight-card' : ''}
                        onSelect={
                            selectableCards.has(card.id) && !busy
                                ? () => play({ kind: 'card', card_id: card.id })
                                : undefined
                        }
                    />
                ))}
                {mine && player.tableau.length === 0 && <span className="muted">No cards yet</span>}
            </div>
            {typeof player.safeNextCardPercentage === 'number' && <SafeOdds chance={player.safeNextCardPercentage} />}
            {mine && (
                <div
                    className={`flip-progress ${numbers >= 5 ? 'close-to-seven' : ''}`}
                    aria-label={`${numbers} of 7 number cards collected`}
                >
                    <span className="progress-pips" aria-hidden="true">
                        {Array.from({ length: 7 }, (_, i) => (
                            <i key={i} className={i < numbers ? 'filled' : ''}>
                                {i < numbers ? '✦' : '·'}
                            </i>
                        ))}
                    </span>
                    <span>
                        {numbers}/7 ·{' '}
                        {player.roundStatus === 'BUSTED'
                            ? 'New round, new luck'
                            : numbers === 7
                              ? 'OPEN 7!'
                              : numbers >= 5
                                ? `${7 - numbers} away from Open 7!`
                                : 'Collect 7 number cards'}
                    </span>
                </div>
            )}
            {feedback && <span className={`score-pop ${feedback.kind}`}>{feedback.label}</span>}
        </div>
    );
}

function SafeOdds({ chance }: { chance: number }) {
    const tone = chance >= 80 ? 'high' : chance >= 50 ? 'medium' : 'low';

    return (
        <div className={`safe-next-card ${tone}`} title="Chance the next card will not bust this player.">
            <span>Safe next card</span>
            <strong>{chance.toFixed(1)}%</strong>
        </div>
    );
}

interface ControlsProps {
    code: string;
    game: RoomView;
    name: (id: string) => string;
    busy: boolean;
    play: (move: Move) => void;
    visit: Visit;
}

function Controls({ code, game, name, busy, play, visit }: ControlsProps) {
    const snap = game.snapshot;
    const moves = game.legalMoves;
    const pending = snap.pendingInteraction;
    const seated = game.role === 'player';

    if (snap.phase === 'WAITING_FOR_DECISION' && moves.canHit) {
        return (
            <div id="controls">
                <button className="big hit" type="button" disabled={busy} onClick={() => play({ kind: 'hit' })}>
                    <kbd className="keyboard-hint" aria-hidden="true">
                        ←
                    </kbd>
                    HIT
                </button>
                <button
                    className="big stay"
                    type="button"
                    disabled={busy || !moves.canStay}
                    title={moves.canStay ? '' : 'You cannot Stay (The Zero)'}
                    onClick={() => play({ kind: 'stay' })}
                >
                    <kbd className="keyboard-hint" aria-hidden="true">
                        →
                    </kbd>
                    STAY
                </button>
            </div>
        );
    }

    if (snap.phase === 'ROUND_SCORING' && !pending && seated) {
        return (
            <div id="controls">
                <button
                    className="big hit"
                    type="button"
                    disabled={busy}
                    onClick={() => visit('put', `/rooms/${code}/game`)}
                >
                    <kbd className="keyboard-hint" aria-hidden="true">
                        ←
                    </kbd>
                    Start next round
                </button>
            </div>
        );
    }

    if (snap.phase === 'GAME_OVER' && game.isHost) {
        return (
            <div id="controls">
                <button
                    className="big hit"
                    type="button"
                    disabled={busy}
                    onClick={() => visit('post', `/rooms/${code}/game`)}
                >
                    Play again
                </button>
                <button
                    className="big stay"
                    type="button"
                    disabled={busy}
                    onClick={() => visit('delete', `/rooms/${code}/game`)}
                >
                    Back to lobby
                </button>
            </div>
        );
    }

    if (pending?.kind === 'ACTION' && pending.awaitingPlayerId === game.you) {
        const pickingCard = Boolean(moves.pendingAction?.validCardIds);
        return (
            <div id="controls" className={pickingCard ? '' : 'target-picker'}>
                <span className="pick-note">
                    {pickingCard
                        ? 'Pick a highlighted card ↑'
                        : `${ruleLabel(pending.ruleId)} — choose a highlighted player`}
                </span>
            </div>
        );
    }

    if (pending?.kind === 'OPEN_7_REWARD' && pending.awaitingPlayerId === game.you) {
        return (
            <div id="controls">
                <button
                    className="big hit"
                    type="button"
                    disabled={busy}
                    onClick={() => play({ kind: 'reward', reward: 'plus15' })}
                >
                    +15 to me
                </button>
                {snap.players
                    .filter((player) => player.id !== game.you)
                    .map((player) => (
                        <button
                            key={player.id}
                            className="big stay"
                            type="button"
                            disabled={busy}
                            onClick={() => play({ kind: 'reward', reward: 'minus15', player_id: player.id })}
                        >
                            −15 → {name(player.id)}
                        </button>
                    ))}
            </div>
        );
    }

    return <div id="controls"></div>;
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

function Scoreboard({
    code,
    snap,
    name,
    onClose,
}: {
    code: string;
    snap: Snapshot;
    name: (id: string) => string;
    onClose: () => void;
}) {
    const variants = snap.config.variantRules;
    const active = [
        variants.straightBonus && 'Straight bonus',
        variants.allowNegativeScores && 'Negative scores',
        variants.open7Penalty && 'Open 7 penalty',
        variants.brutalModifierTargeting && 'Brutal targeting',
    ].filter(Boolean);

    useEffect(() => {
        const onKey = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [onClose]);

    return (
        <div
            className="scoreboard-overlay"
            role="dialog"
            aria-modal="true"
            aria-labelledby="scoreboardTitle"
            onClick={(event) => event.target === event.currentTarget && onClose()}
        >
            <section className="scoreboard-panel">
                <div className="scoreboard-heading">
                    <div>
                        <h2 id="scoreboardTitle">Room {code}</h2>
                        <p className="scoreboard-stats">
                            {formatMode(snap.config.mode)} · target {snap.config.targetScore} ·{' '}
                            {active.join(' · ') || 'standard rules'}
                        </p>
                    </div>
                    <button className="scoreboard-close" type="button" aria-label="Close scoreboard" onClick={onClose}>
                        ✕
                    </button>
                </div>
                <div className="scoreboard-table-wrap">
                    <table className="scoreboard-table">
                        <thead>
                            <tr>
                                <th scope="col">Round</th>
                                {snap.players.map((player) => (
                                    <th
                                        key={player.id}
                                        scope="col"
                                        className={player.id === snap.winnerPlayerId ? 'winner' : ''}
                                    >
                                        {isUser(player.id) ? (
                                            <Link className="player-link" href={`/players/${player.id}`}>
                                                {name(player.id)}
                                            </Link>
                                        ) : (
                                            <span>{name(player.id)}</span>
                                        )}
                                    </th>
                                ))}
                            </tr>
                        </thead>
                        <tbody>
                            {snap.roundScores.map((round) => (
                                <tr key={round.roundNumber}>
                                    <th scope="row">
                                        <span className="round-word">Round </span>
                                        {round.roundNumber}
                                    </th>
                                    {snap.players.map((player) => (
                                        <td key={player.id}>{round.scores[player.id] ?? 0}</td>
                                    ))}
                                </tr>
                            ))}
                            {snap.roundScores.length === 0 && (
                                <tr>
                                    <td colSpan={snap.players.length + 1} className="scoreboard-empty">
                                        Round scores will appear here.
                                    </td>
                                </tr>
                            )}
                        </tbody>
                        <tfoot>
                            <tr>
                                <th scope="row">Total</th>
                                {snap.players.map((player) => (
                                    <td key={player.id} className={player.id === snap.winnerPlayerId ? 'winner' : ''}>
                                        {player.totalScore}
                                    </td>
                                ))}
                            </tr>
                        </tfoot>
                    </table>
                </div>
            </section>
        </div>
    );
}
