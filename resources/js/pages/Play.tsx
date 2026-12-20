import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import Layout from '../components/Layout';
import ModeOptions, { DEFAULT_OPTIONS, type RoomOptions } from '../components/ModeOptions';
import { Controls, GameTable, type Move, Scoreboard, useTableEffects, useTableKeys } from '../components/Table';
import { celebrate } from '../lib/motion';
import { type Change, type Command, type Engine, type GameState, loadEngine } from '../lib/engine';
import type { GameEvent, TableGame } from '../types';

const GAME_KEY = 'open7.local-game';
const SETUP_KEY = 'open7.local-setup';
const MAX_PLAYERS = 6;
/** Matches the server's default pause, so people can follow what each bot does. */
const BOT_THINKING_MS = 900;
const MIN_TARGET = 50;
const MAX_TARGET = 1000;

interface Seat {
    id: string;
    name: string;
    isBot: boolean;
}

interface Setup {
    options: RoomOptions;
    players: string[];
    bots: number;
}

/** A game on this device, saved after every move so closing the app doesn't lose it. */
interface LocalGame {
    seats: Seat[];
    state: GameState;
    events: GameEvent[];
    version: number;
    /** The person holding the device: the human the game waits on, or the last one it did. */
    you: string;
}

function read<T>(key: string): T | null {
    try {
        return JSON.parse(localStorage.getItem(key) ?? 'null') as T | null;
    } catch {
        return null;
    }
}

function write(key: string, value: unknown) {
    try {
        if (value === null) localStorage.removeItem(key);
        else localStorage.setItem(key, JSON.stringify(value));
    } catch {
        // Private browsing or a full disk: the game still plays, it just isn't saved.
    }
}

export default function Play() {
    const [engine, setEngine] = useState<Engine | null>(null);
    const [failed, setFailed] = useState(false);
    const [game, setGame] = useState<LocalGame | null>(null);

    useEffect(() => {
        loadEngine().then(
            (engine) => {
                setGame(resumable(engine, read<LocalGame>(GAME_KEY)));
                setEngine(engine);
            },
            (error: unknown) => {
                console.error(error);
                setFailed(true);
            },
        );
    }, []);

    useEffect(() => {
        if (engine) write(GAME_KEY, game);
    }, [engine, game]);

    if (failed) {
        return (
            <Layout title="Play offline" local>
                <section className="panel">
                    <h2>Couldn’t load the game</h2>
                    <p className="muted">
                        Open this page once while you’re online, and it will work offline after that.
                    </p>
                </section>
            </Layout>
        );
    }

    if (!engine) {
        return (
            <Layout title="Play offline" local>
                <section className="panel">
                    <p className="muted">Shuffling the deck…</p>
                </section>
            </Layout>
        );
    }

    if (!game) {
        return <SetupForm onStart={(setup) => setGame(newGame(engine, setup))} />;
    }

    return <LocalTable engine={engine} game={game} setGame={setGame} />;
}

/** A game saved by an older version of the app may no longer fit the engine, so it's dropped rather than resumed. */
function resumable(engine: Engine, game: LocalGame | null): LocalGame | null {
    if (!game) return null;
    try {
        engine.view(game.state, game.you);
        return game;
    } catch {
        return null;
    }
}

function seatsFor(setup: Setup): Seat[] {
    const humans = setup.players.map((name, index) => ({
        id: `p${index + 1}`,
        name: name.trim() || (setup.players.length === 1 ? 'You' : `Player ${index + 1}`),
        isBot: false,
    }));
    const bots = Array.from({ length: setup.bots }, (_, index) => ({
        id: `bot-${index + 1}`,
        name: `Bot ${index + 1}`,
        isBot: true,
    }));

    return [...humans, ...bots];
}

function newGame(engine: Engine, setup: Setup): LocalGame {
    const seats = seatsFor(setup);
    const { state, events } = engine.newGame(setup.options, seats);

    return holder(engine, { seats, state, events, version: 1, you: seats[0].id });
}

/** Hands the device to whichever human the game now waits on. */
function holder(engine: Engine, game: LocalGame): LocalGame {
    const awaiting = engine.view(game.state, game.you).awaiting;
    if (!awaiting || awaiting.isBot || awaiting.playerId === game.you) return game;

    return { ...game, you: awaiting.playerId };
}

function toCommand(move: Move): Command {
    switch (move.kind) {
        case 'hit':
            return { type: 'HIT' };
        case 'stay':
            return { type: 'STAY' };
        case 'target':
            return { type: 'SELECT_PLAYER_TARGET', targetPlayerId: move.player_id };
        case 'card':
            return { type: 'SELECT_CARD_TARGET', cardId: move.card_id };
        case 'reward':
            return {
                type: 'SELECT_OPEN_7_REWARD',
                choice: move.reward === 'plus15' ? 'PLUS_15' : 'MINUS_15',
                targetPlayerId: move.player_id,
            };
    }
}

function LocalTable({
    engine,
    game,
    setGame,
}: {
    engine: Engine;
    game: LocalGame;
    setGame: (game: LocalGame | null) => void;
}) {
    const [error, setError] = useState<string | null>(null);
    const [scoreboardOpen, setScoreboardOpen] = useState(false);

    const view = useMemo(() => engine.view(game.state, game.you), [engine, game.state, game.you]);
    const solo = game.seats.filter((seat) => !seat.isBot).length === 1;
    const name = useCallback(
        (id: string) =>
            solo && id === game.you ? 'You' : (game.seats.find((seat) => seat.id === id)?.name ?? 'Player'),
        [game.seats, game.you, solo],
    );
    const table: TableGame = {
        version: game.version,
        you: game.you,
        snapshot: view.snapshot,
        legalMoves: view.legalMoves,
        events: game.events,
    };
    const effects = useTableEffects(table, name);

    const apply = useCallback(
        (change: () => Change) => {
            try {
                const { state, events } = change();
                setError(null);
                setGame(holder(engine, { ...game, state, events, version: game.version + 1 }));
            } catch (failure) {
                setError(failure instanceof Error ? failure.message : String(failure));
            }
        },
        [engine, game, setGame],
    );

    const play = useCallback(
        (move: Move) => apply(() => engine.play(game.state, game.you, toCommand(move))),
        [apply, engine, game.state, game.you],
    );
    const nextRound = useCallback(
        () => apply(() => engine.play(game.state, game.you, { type: 'START_NEXT_ROUND' })),
        [apply, engine, game.state, game.you],
    );
    useTableKeys(table, { busy: scoreboardOpen, seated: true, play, onNextRound: nextRound });
    useHandoffBanner(solo ? null : (game.seats.find((seat) => seat.id === game.you)?.name ?? null), effects);

    const botUp = view.awaiting?.isBot === true;
    useEffect(() => {
        if (!botUp) return;
        const timer = setTimeout(() => apply(() => engine.bot(game.state)), BOT_THINKING_MS);
        return () => clearTimeout(timer);
    }, [botUp, apply, engine, game.state]);

    const quit = () => {
        if (view.snapshot.phase === 'GAME_OVER' || confirm('End this game? It can’t be picked up again.'))
            setGame(null);
    };

    const badge = (
        <>
            <button className="room-badge scoreboard-button" type="button" onClick={() => setScoreboardOpen(true)}>
                Scoreboard
            </button>
            {view.snapshot.phase !== 'GAME_OVER' && (
                <button type="button" className="leave-table" onClick={quit}>
                    End game
                </button>
            )}
        </>
    );

    return (
        <Layout title="Play offline" inRoom local actions={badge}>
            <section id="gameView">
                <GameTable game={table} name={name} busy={false} play={play} effects={effects} seated />
            </section>

            {error && <div id="statusBar">{error}</div>}

            <div className="table-dock">
                <Controls
                    game={table}
                    name={name}
                    busy={false}
                    play={play}
                    seated
                    onNextRound={nextRound}
                    gameOver={{
                        playAgain: () =>
                            apply(() => engine.play(game.state, game.state.hostPlayerId, { type: 'PLAY_AGAIN' })),
                        leave: quit,
                        leaveLabel: 'New game',
                    }}
                />
                <p className="round-summary">Round {view.snapshot.roundNumber}</p>
            </div>

            {scoreboardOpen && (
                <Scoreboard
                    title="Scoreboard"
                    snap={view.snapshot}
                    name={name}
                    onClose={() => setScoreboardOpen(false)}
                />
            )}
        </Layout>
    );
}

/** Announces whose turn it is whenever the device changes hands, once any event banner has cleared. */
function useHandoffBanner(holder: string | null, effects: ReturnType<typeof useTableEffects>) {
    const [pending, setPending] = useState<string | null>(null);
    const announced = useRef<string | null>(null);
    const { banner, showBanner } = effects;

    useEffect(() => {
        if (holder !== announced.current) setPending(holder);
        announced.current = holder;
    }, [holder]);

    useEffect(() => {
        if (!pending || banner) return;
        // Waits a beat, so an event banner set by this same move (like BUSTED) shows first.
        const timer = setTimeout(() => {
            showBanner(`${pending}’s turn`, 'good');
            celebrate(document.getElementById('myArea'));
            setPending(null);
        }, 60);
        return () => clearTimeout(timer);
    }, [pending, banner, showBanner]);
}

function SetupForm({ onStart }: { onStart: (setup: Setup) => void }) {
    const [setup, setSetup] = useState<Setup>({ options: DEFAULT_OPTIONS, players: [''], bots: 2 });
    const [errors, setErrors] = useState<Record<string, string>>({});
    useEffect(() => {
        const saved = read<Setup>(SETUP_KEY);
        if (saved) setSetup(saved);
    }, []);

    const { players, bots } = setup;
    const seats = players.length + bots;
    const update = (next: Partial<Setup>) => {
        setSetup({ ...setup, ...next });
        setErrors({});
    };
    const rename = (index: number, name: string) =>
        update({ players: players.map((player, i) => (i === index ? name : player)) });

    const start = () => {
        const target = setup.options.target_score;
        if (!Number.isInteger(target) || target < MIN_TARGET || target > MAX_TARGET) {
            setErrors({ target_score: `Pick a whole number from ${MIN_TARGET} to ${MAX_TARGET}.` });
            return;
        }
        try {
            onStart(setup);
            write(SETUP_KEY, setup);
        } catch (failure) {
            setErrors({ start: failure instanceof Error ? failure.message : String(failure) });
        }
    };

    return (
        <Layout title="Play offline" local>
            <section className="panel" id="localSetup">
                <h2>Play on this device</h2>
                <p className="muted">
                    Play against bots, or add players and pass the device around. Works without a connection, and
                    nothing here counts toward the rankings.
                </p>

                <h3>Players</h3>
                <ul className="local-players">
                    {players.map((player, index) => (
                        <li key={index}>
                            <input
                                aria-label={`Player ${index + 1} name`}
                                maxLength={20}
                                placeholder={players.length === 1 ? 'You' : `Player ${index + 1}`}
                                value={player}
                                onChange={(event) => rename(index, event.target.value)}
                            />
                            {players.length > 1 && (
                                <button
                                    type="button"
                                    className="remove-bot"
                                    aria-label={`Remove ${player || `player ${index + 1}`}`}
                                    onClick={() => update({ players: players.filter((_, i) => i !== index) })}
                                >
                                    Remove
                                </button>
                            )}
                        </li>
                    ))}
                </ul>
                <div className="bot-controls">
                    <button
                        type="button"
                        disabled={seats >= MAX_PLAYERS}
                        onClick={() => update({ players: [...players, ''] })}
                    >
                        ＋ Add player
                    </button>
                    <small>Everyone takes their turn on this screen.</small>
                </div>

                <h3>Bots</h3>
                <div className="bot-controls">
                    <button
                        type="button"
                        aria-label="One bot fewer"
                        disabled={bots === 0}
                        onClick={() => update({ bots: bots - 1 })}
                    >
                        −
                    </button>
                    <strong aria-live="polite">{bots}</strong>
                    <button
                        type="button"
                        aria-label="One more bot"
                        disabled={seats >= MAX_PLAYERS}
                        onClick={() => update({ bots: bots + 1 })}
                    >
                        ＋
                    </button>
                    <small>Bots usually play safe, with occasional risks. Up to 6 players total.</small>
                </div>

                <ModeOptions
                    options={setup.options}
                    onChange={(options) => update({ options })}
                    errors={errors}
                    visibility={false}
                />
                {errors.start && <p className="error">{errors.start}</p>}

                <button className="primary" type="button" disabled={seats < 2} onClick={start}>
                    Start game
                </button>
            </section>
        </Layout>
    );
}
