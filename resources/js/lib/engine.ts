import type { GameEvent, LegalMoves, Snapshot } from '../types';
import type { RoomOptions } from '../components/ModeOptions';
import engineUrl from './engine.wasm?url';

/** The engine's full game state, deck order included. The page only stores it and hands it back. */
export type GameState = { phase: Snapshot['phase']; hostPlayerId: string } & Record<string, unknown>;

export type Command =
    | { type: 'HIT' | 'STAY' | 'START_NEXT_ROUND' | 'PLAY_AGAIN' }
    | { type: 'SELECT_PLAYER_TARGET'; targetPlayerId: string }
    | { type: 'SELECT_CARD_TARGET'; cardId: number }
    | { type: 'SELECT_OPEN_7_REWARD'; choice: 'PLUS_15' | 'MINUS_15'; targetPlayerId?: string };

export interface Change {
    state: GameState;
    events: GameEvent[];
}

export interface View {
    snapshot: Snapshot;
    legalMoves: LegalMoves;
    awaiting: { playerId: string; isBot: boolean } | null;
}

export interface Engine {
    newGame(options: RoomOptions, seats: { id: string; isBot: boolean }[]): Change;
    play(state: GameState, playerId: string, command: Command): Change;
    bot(state: GameState): Change;
    view(state: GameState, viewer: string): View;
}

interface Exports {
    memory: WebAssembly.Memory;
    allocate(len: number): number;
    release(ptr: number, len: number): void;
    call(ptr: number, len: number): bigint;
}

let loading: Promise<Engine> | null = null;

/** The Rust rules engine from src/game, compiled to WebAssembly so games run without the server. */
export function loadEngine(): Promise<Engine> {
    loading ??= instantiate().catch((error: unknown) => {
        loading = null;
        throw error;
    });
    return loading;
}

async function instantiate(): Promise<Engine> {
    let memory: WebAssembly.Memory | null = null;
    const imports = {
        env: {
            fill_random(ptr: number, len: number) {
                // getRandomValues fills at most 64 KiB at a time.
                for (let offset = 0; offset < len; offset += 65_536) {
                    crypto.getRandomValues(
                        new Uint8Array(memory!.buffer, ptr + offset, Math.min(65_536, len - offset)),
                    );
                }
            },
        },
    };
    // Not instantiateStreaming, which needs an application/wasm content type that a static host may not send.
    const response = await fetch(engineUrl);
    if (!response.ok) throw new Error(`The game engine failed to load (${response.status})`);
    const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), imports);
    const wasm = instance.exports as unknown as Exports;
    memory = wasm.memory;

    const call = <T>(request: object): T => {
        const input = new TextEncoder().encode(JSON.stringify(request));
        const ptr = wasm.allocate(input.length);
        new Uint8Array(wasm.memory.buffer, ptr, input.length).set(input);
        const packed = wasm.call(ptr, input.length);
        wasm.release(ptr, input.length);

        const outputPtr = Number(packed >> 32n);
        const outputLen = Number(packed & 0xffff_ffffn);
        const output = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, outputPtr, outputLen));
        wasm.release(outputPtr, outputLen);

        const response = JSON.parse(output) as T | { error: string };
        if (response && typeof response === 'object' && 'error' in response) throw new Error(response.error);
        return response as T;
    };

    return {
        newGame: (options, seats) => call({ op: 'newGame', options, seats }),
        play: (state, playerId, command) => call({ op: 'play', state, playerId, command }),
        bot: (state) => call({ op: 'bot', state }),
        view: (state, viewer) => call({ op: 'view', state, viewer }),
    };
}
