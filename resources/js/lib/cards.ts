export const RULE_LABELS: Record<string, string> = {
    ...Object.fromEntries([2, 4, 6, 8, 10].map((n) => [`VENGEANCE_MINUS_${n}`, `−${n} modifier`])),
    VENGEANCE_DIV2: '÷2 modifier',
    CLASSIC_FREEZE: 'Freeze',
    CLASSIC_FLIP_THREE: 'Flip Three',
    CLASSIC_SECOND_CHANCE: 'Second Chance',
    VENGEANCE_JUST_ONE_MORE: 'Just One More',
    VENGEANCE_FLIP_FOUR: 'Flip Four',
    VENGEANCE_STEAL: 'Steal',
    VENGEANCE_SWAP: 'Swap',
    VENGEANCE_DISCARD: 'Discard',
};

// Bump with public/sw.js whenever resources/art/cards/render.sh renders new art.
const ART_VERSION = 6;

/** Every card is a PNG rendered from resources/art/cards, at 300px wide plus a 160px copy for 1× screens. */
const art = (name: string) => `/assets/cards/${name}.png?v=${ART_VERSION}`;
const classic = (name: string) => art(`classic/${name}`);
const vengeance = (name: string) => art(`vengeance/${name}`);

export const CARD_BACK = classic('back');

export const CARD_ART: Record<string, string> = {
    ...Object.fromEntries(Array.from({ length: 13 }, (_, n) => [`CLASSIC_${n}`, classic(`number-${n}`)])),
    ...Object.fromEntries(Array.from({ length: 12 }, (_, n) => [`VENGEANCE_${n + 1}`, classic(`number-${n + 1}`)])),
    ...Object.fromEntries([2, 4, 6, 8, 10].map((n) => [`CLASSIC_PLUS_${n}`, classic(`plus-${n}`)])),
    ...Object.fromEntries([2, 4, 6, 8, 10].map((n) => [`VENGEANCE_MINUS_${n}`, vengeance(`minus-${n}`)])),
    CLASSIC_X2: classic('times-2'),
    CLASSIC_FREEZE: art('freeze'),
    CLASSIC_FLIP_THREE: art('flip-three'),
    CLASSIC_SECOND_CHANCE: art('second-chance'),
    VENGEANCE_13: vengeance('number-13'),
    VENGEANCE_ZERO: vengeance('zero'),
    VENGEANCE_UNLUCKY_7: vengeance('unlucky-7'),
    VENGEANCE_LUCKY_13: vengeance('lucky-13'),
    VENGEANCE_DIV2: vengeance('divide-2'),
    VENGEANCE_JUST_ONE_MORE: vengeance('just-one-more'),
    VENGEANCE_FLIP_FOUR: vengeance('flip-four'),
    VENGEANCE_STEAL: vengeance('steal'),
    VENGEANCE_SWAP: vengeance('swap'),
    VENGEANCE_DISCARD: vengeance('discard'),
};

/** The 160px copy of a card, which 1× screens shrink cleanly; the 300px one is for sharper screens. */
export function cardSrcSet(src: string): string {
    return `${src.replace('.png?', '-160.png?')} 160w, ${src} 300w`;
}

export const NUMBER_COLORS = [
    '#5b6b7a',
    '#4d9de0',
    '#3fb57b',
    '#e0a030',
    '#e07040',
    '#d94f6a',
    '#8a63d2',
    '#3fb5c7',
    '#f0c030',
    '#4d7de0',
    '#7fb543',
    '#e0568f',
    '#2fbf71',
];

export function cardValue(ruleId: string): number | null {
    const match = /_(\d+)$/.exec(ruleId);
    return match ? Number(match[1]) : null;
}

const ACTION_ICONS: Record<string, string> = {
    CLASSIC_FREEZE: '🔒',
    CLASSIC_FLIP_THREE: '3',
    CLASSIC_SECOND_CHANCE: '🛡',
    VENGEANCE_JUST_ONE_MORE: '+1',
    VENGEANCE_FLIP_FOUR: '4',
    VENGEANCE_STEAL: '⇋',
    VENGEANCE_SWAP: '⇄',
    VENGEANCE_DISCARD: '✕',
};

export function cardFace(ruleId: string): { face: string; sub: string } {
    if (ACTION_ICONS[ruleId]) return { face: ACTION_ICONS[ruleId], sub: RULE_LABELS[ruleId] ?? '' };
    if (ruleId === 'VENGEANCE_ZERO') return { face: '0', sub: 'The Zero' };
    if (ruleId === 'VENGEANCE_UNLUCKY_7') return { face: '7', sub: 'Unlucky' };
    if (ruleId === 'VENGEANCE_LUCKY_13') return { face: '13', sub: 'Lucky 13' };
    if (ruleId === 'CLASSIC_X2') return { face: '×2', sub: 'Modifier' };
    if (ruleId === 'VENGEANCE_DIV2') return { face: '÷2', sub: 'Modifier' };
    if (ruleId.startsWith('CLASSIC_PLUS_')) return { face: `+${ruleId.slice(13)}`, sub: 'Modifier' };
    if (ruleId.startsWith('VENGEANCE_MINUS_')) return { face: `−${ruleId.slice(16)}`, sub: 'Modifier' };

    return { face: String(cardValue(ruleId)), sub: ruleId.startsWith('VENGEANCE') ? 'vengeance' : '' };
}

export function ruleLabel(ruleId: string): string {
    return RULE_LABELS[ruleId] ?? ruleId;
}

export function formatMode(mode: string): string {
    return mode.charAt(0) + mode.slice(1).toLowerCase();
}
