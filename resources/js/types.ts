export type Mode = 'CLASSIC' | 'VENGEANCE' | 'MIXED';
export type Phase =
    | 'LOBBY'
    | 'ROUND_SETUP'
    | 'INITIAL_DEAL'
    | 'WAITING_FOR_DECISION'
    | 'WAITING_FOR_ACTION'
    | 'FORCED_DRAW'
    | 'ROUND_SCORING'
    | 'GAME_OVER';
export type TurnStatus = 'PLAYING' | 'STAYED' | 'FROZEN' | 'BUSTED' | 'OPEN_7';
export type Category = 'NUMBER' | 'MODIFIER' | 'ACTION';

export interface User {
    id: string;
    name: string;
    guest: boolean;
}

export interface SharedProps {
    [key: string]: unknown;
    name: string;
    auth: { user: User | null };
    vapidPublicKey: string | null;
    friendRequests: number;
    errors: Record<string, string>;
}

export interface Card {
    id: number;
    ruleId: string;
    category: Category;
    sourceDeck: 'CLASSIC' | 'VENGEANCE';
}

export interface VariantRules {
    allowNegativeScores: boolean;
    open7Penalty: boolean;
    brutalModifierTargeting: boolean;
    straightBonus: boolean;
}

export interface GameConfig {
    mode: Mode;
    targetScore: number;
    variantRules: VariantRules;
}

export interface PublicPlayer {
    id: string;
    isBot: boolean;
    totalScore: number;
    roundStatus: TurnStatus;
    tableau: Card[];
    straightCardIds: number[];
    safeNextCardPercentage?: number | null;
}

export type PendingInteraction =
    | {
          kind: 'ACTION';
          sourcePlayerId: string;
          sourceCardId: number;
          ruleId: string;
          validTargetIds: string[];
          awaitingPlayerId: string;
          validCardIds: number[] | null;
          chosenActorCardId: number | null;
      }
    | { kind: 'OPEN_7_REWARD'; playerId: string; awaitingPlayerId: string }
    | { kind: 'FORCED_DRAW'; targetPlayerId: string; cardsRemaining: number; ruleId: string };

export interface Snapshot {
    phase: Phase;
    roundNumber: number;
    roundScores: { roundNumber: number; scores: Record<string, number> }[];
    currentPlayerId: string | null;
    config: GameConfig;
    hostPlayerId: string;
    players: PublicPlayer[];
    cardsRemainingInDeck: number;
    discardPileCount: number;
    pendingInteraction: PendingInteraction | null;
    winnerPlayerId: string | null;
}

export interface LegalMoves {
    canHit: boolean;
    canStay: boolean;
    pendingAction?: { ruleId: string; validTargetIds: string[]; validCardIds?: number[] };
    open7RewardChoiceRequired: boolean;
}

export type GameEvent = { type: string } & Record<string, unknown>;

/** What a game table shows: the public snapshot from one seat, and what changed since the last version. */
export interface TableGame {
    version: number;
    you: string;
    snapshot: Snapshot;
    legalMoves: LegalMoves;
    events: GameEvent[];
}

export interface RoomView extends TableGame {
    role: 'player' | 'waiting' | 'spectator';
    isHost: boolean;
    names: Record<string, string>;
    waitlist: string[];
    deadlineInMs: number | null;
    isPublic: boolean;
    startsInMs: number | null;
    botPlaysForYou: boolean;
}

/** A message for the user, shown as a toast in the app and as a push notification on subscribed devices. */
export interface Notice {
    title: string;
    body: string;
    tag: string;
    url: string;
}

export interface Friend {
    id: string;
    name: string;
    friendshipId: number;
}
