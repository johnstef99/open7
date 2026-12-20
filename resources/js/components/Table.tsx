import { Link } from '@inertiajs/react';
import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import { formatMode, ruleLabel } from '../lib/cards';
import { captureTable, playCardMotions, playOutcome, playShuffle, throwActionCard } from '../lib/motion';
import { playEventSound, playYourTurn } from '../lib/sound';
import type { GameEvent, PublicPlayer, Snapshot, TableGame, TurnStatus } from '../types';
import CardView from './CardView';

const STATUS_LABELS: Record<TurnStatus, string> = {
    PLAYING: '',
    STAYED: 'stayed',
    FROZEN: 'frozen',
    BUSTED: 'busted',
    OPEN_7: 'open 7!',
};

export type Move =
    | { kind: 'hit' | 'stay' }
    | { kind: 'target'; player_id: string }
    | { kind: 'card'; card_id: number }
    | { kind: 'reward'; reward: 'plus15' | 'minus15'; player_id?: string };

/** A reaction showing on someone's tile; the id restarts its animation when they react again. */
export interface TileReaction {
    id: number;
    emote: string;
}

interface Banner {
    text: string;
    tone: string;
}

interface Feedback {
    label: string;
    kind: string;
}

/** Card motion, sounds, banners, and score pops for each new version of the game. */
export function useTableEffects(game: TableGame, name: (id: string) => string) {
    const snap = game.snapshot;
    const [banner, setBanner] = useState<Banner | null>(null);
    const [feedback, setFeedback] = useState<Record<string, Feedback>>({});

    const lastVersion = useRef(game.version);
    const motionVersion = useRef(game.version);
    const tableShots = useRef<ReturnType<typeof captureTable>>(new Map());
    const previousPending = useRef(snap.pendingInteraction);
    const wasMyDecision = useRef(false);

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
    useEffect(() => {
        if (myDecision && !wasMyDecision.current) playYourTurn();
        wasMyDecision.current = myDecision;
    }, [myDecision]);

    return { banner, feedback, showBanner };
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

export function awaitingPlayer(snap: Snapshot): string | null {
    const pending = snap.pendingInteraction;
    if (pending?.kind === 'ACTION' || pending?.kind === 'OPEN_7_REWARD') return pending.awaitingPlayerId;
    return snap.phase === 'WAITING_FOR_DECISION' ? snap.currentPlayerId : null;
}

interface GameTableProps {
    game: TableGame;
    name: (id: string) => string;
    busy: boolean;
    play: (move: Move) => void;
    effects: ReturnType<typeof useTableEffects>;
    /** Whether `game.you` has a seat; a spectator sees every seat across the top. */
    seated: boolean;
    secondsLeft?: number | null;
    /** Tags shown after a player's name, like who's talking or offline. */
    tags?: (playerId: string) => ReactNode;
    reactions?: Record<string, TileReaction>;
}

/** The banner, the other players, the piles, and your own seat. */
export function GameTable({
    game,
    name,
    busy,
    play,
    effects,
    seated,
    secondsLeft = null,
    tags,
    reactions = {},
}: GameTableProps) {
    const { snapshot: snap, you } = game;
    const myDecision = snap.phase === 'WAITING_FOR_DECISION' && game.legalMoves.canHit;
    const pickingPlayer =
        snap.pendingInteraction?.kind === 'ACTION' &&
        snap.pendingInteraction.awaitingPlayerId === you &&
        !game.legalMoves.pendingAction?.validCardIds;
    const seat = (player: PublicPlayer, mine = false) => (
        <PlayerArea
            key={player.id}
            mine={mine}
            player={player}
            game={game}
            name={name}
            feedback={effects.feedback[player.id]}
            reaction={reactions[player.id]}
            tags={tags?.(player.id)}
            play={play}
            busy={busy}
        />
    );

    return (
        <>
            {effects.banner && (
                <div id="bigBanner" className={effects.banner.tone}>
                    <div className="inner">{effects.banner.text}</div>
                </div>
            )}

            <div id="table">
                <div id="opponents">
                    {snap.players.filter((player) => player.id !== you).map((player) => seat(player))}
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
                        {awaitingPlayer(snap) && secondsLeft !== null && (
                            <small className="muted"> · {secondsLeft}s</small>
                        )}
                        {pickingPlayer && <small className="pick-hint">Choose a highlighted player</small>}
                    </div>
                    <div className="pile">
                        <div className="card discardghost"></div>
                        <span>discard {snap.discardPileCount}</span>
                    </div>
                </div>

                {seated ? (
                    seat(
                        snap.players.find((player) => player.id === you)!,
                        true,
                    )
                ) : (
                    <div id="myArea">
                        <div className="spectator-table-note">
                            You’re watching this table. All cards and scores update live.
                        </div>
                    </div>
                )}
            </div>
        </>
    );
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
    game: TableGame;
    name: (id: string) => string;
    feedback?: Feedback;
    reaction?: TileReaction;
    tags?: ReactNode;
    play: (move: Move) => void;
    busy: boolean;
    mine?: boolean;
}

function PlayerArea({ player, game, name, feedback, reaction, tags, play, busy, mine = false }: PlayerAreaProps) {
    const snap = game.snapshot;
    const pending = snap.pendingInteraction;
    const selectableCards = new Set(game.legalMoves.pendingAction?.validCardIds ?? []);
    const choosingPlayer =
        pending?.kind === 'ACTION' &&
        pending.awaitingPlayerId === game.you &&
        !game.legalMoves.pendingAction?.validCardIds &&
        pending.validTargetIds.includes(player.id);
    const straight = new Set(player.straightCardIds.length >= 5 ? player.straightCardIds : []);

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
                    {tags}{' '}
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
    game: TableGame;
    name: (id: string) => string;
    busy: boolean;
    play: (move: Move) => void;
    seated: boolean;
    onNextRound: () => void;
    /** The buttons for a finished game, shown only to whoever may start the next one. */
    gameOver?: { playAgain: () => void; leave: () => void; leaveLabel: string };
}

/** Hit and Stay, or whatever else the game is waiting on you for. */
export function Controls({ game, name, busy, play, seated, onNextRound, gameOver }: ControlsProps) {
    const snap = game.snapshot;
    const moves = game.legalMoves;
    const pending = snap.pendingInteraction;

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
                <button className="big hit" type="button" disabled={busy} onClick={onNextRound}>
                    <kbd className="keyboard-hint" aria-hidden="true">
                        ←
                    </kbd>
                    Start next round
                </button>
            </div>
        );
    }

    if (snap.phase === 'GAME_OVER' && gameOver) {
        return (
            <div id="controls">
                <button className="big hit" type="button" disabled={busy} onClick={gameOver.playAgain}>
                    Play again
                </button>
                <button className="big stay" type="button" disabled={busy} onClick={gameOver.leave}>
                    {gameOver.leaveLabel}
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

/** Arrow keys for Hit, Stay, and starting the next round. */
export function useTableKeys(
    game: TableGame,
    {
        busy,
        seated,
        play,
        onNextRound,
    }: { busy: boolean; seated: boolean; play: (move: Move) => void; onNextRound: () => void },
) {
    const snap = game.snapshot;
    const myDecision = snap.phase === 'WAITING_FOR_DECISION' && game.legalMoves.canHit;
    const canStartNextRound = snap.phase === 'ROUND_SCORING' && !snap.pendingInteraction && seated;
    const canStay = game.legalMoves.canStay;

    useEffect(() => {
        const onKey = (event: KeyboardEvent) => {
            if (event.repeat || event.ctrlKey || event.metaKey || event.altKey || busy) return;
            if (event.target instanceof Element && event.target.closest('input, textarea, select')) return;
            if (myDecision && event.key === 'ArrowLeft') play({ kind: 'hit' });
            if (myDecision && event.key === 'ArrowRight' && canStay) play({ kind: 'stay' });
            if (canStartNextRound && event.key === 'ArrowLeft') onNextRound();
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [busy, myDecision, canStartNextRound, canStay, play, onNextRound]);
}

interface ScoreboardProps {
    title: string;
    snap: Snapshot;
    name: (id: string) => string;
    /** A profile link for players who have one. */
    profile?: (playerId: string) => string | null;
    onClose: () => void;
}

export function Scoreboard({ title, snap, name, profile = () => null, onClose }: ScoreboardProps) {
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
                        <h2 id="scoreboardTitle">{title}</h2>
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
                                {snap.players.map((player) => {
                                    const href = profile(player.id);
                                    return (
                                        <th
                                            key={player.id}
                                            scope="col"
                                            className={player.id === snap.winnerPlayerId ? 'winner' : ''}
                                        >
                                            {href ? (
                                                <Link className="player-link" href={href}>
                                                    {name(player.id)}
                                                </Link>
                                            ) : (
                                                <span>{name(player.id)}</span>
                                            )}
                                        </th>
                                    );
                                })}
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
