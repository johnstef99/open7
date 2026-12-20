// Presentation-only animations. The flying cards are copies of what was on screen before the update;
// they never delay moves or change the game.
import type { GameEvent, PendingInteraction } from '../types';

interface CardShot {
    rect: DOMRect;
    clone: HTMLElement;
    label: string;
}

interface Motion {
    cardId: number;
    from: string;
    to?: string;
    kind: 'steal' | 'swap' | 'discard';
    direction: number;
}

const reducedMotion = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

function tableCards(): HTMLElement[] {
    return [...document.querySelectorAll<HTMLElement>('#myArea .card[data-card-id], #opponents .card[data-card-id]')];
}

function findCard(id: number): HTMLElement | undefined {
    return tableCards().find((card) => card.dataset.cardId === String(id));
}

/** Remembers where every table card is, so the next update can fly cards from their old spots. */
export function captureTable(): Map<number, CardShot> {
    const shots = new Map<number, CardShot>();
    for (const card of tableCards()) {
        const rect = card.getBoundingClientRect();
        if (!rect.width || !rect.height) continue;
        shots.set(Number(card.dataset.cardId), {
            rect,
            clone: card.cloneNode(true) as HTMLElement,
            label: card.getAttribute('aria-label') ?? 'card',
        });
    }
    return shots;
}

function planMotions(events: GameEvent[], previousPending: PendingInteraction | null): Motion[] {
    const motions: Motion[] = [];
    for (const event of events) {
        if (event.type === 'CARD_TRANSFERRED' && event.fromPlayerId !== event.toPlayerId) {
            motions.push({
                cardId: Number(event.cardId),
                from: String(event.fromPlayerId),
                to: String(event.toPlayerId),
                kind: 'steal',
                direction: 1,
            });
        }
        if (event.type === 'CARD_SWAPPED') {
            motions.push({
                cardId: Number(event.cardAId),
                from: String(event.playerAId),
                to: String(event.playerBId),
                kind: 'swap',
                direction: 1,
            });
            motions.push({
                cardId: Number(event.cardBId),
                from: String(event.playerBId),
                to: String(event.playerAId),
                kind: 'swap',
                direction: -1,
            });
        }
    }
    // Only a Discard action's removal is worth showing; round cleanup and consumed cards are routine.
    if (previousPending?.kind === 'ACTION' && previousPending.ruleId === 'VENGEANCE_DISCARD') {
        const discarded = events.find((event) => event.type === 'CARD_DISCARDED' && event.fromPlayerId != null);
        if (discarded) {
            motions.push({
                cardId: Number(discarded.cardId),
                from: String(discarded.fromPlayerId),
                kind: 'discard',
                direction: 1,
            });
        }
    }
    return motions;
}

/** Flies stolen, swapped and discarded cards from where they were to where they are now. */
export function playCardMotions(
    events: GameEvent[],
    previousPending: PendingInteraction | null,
    before: Map<number, CardShot>,
    name: (id: string) => string,
) {
    if (document.hidden) return;
    revealCards(before);
    for (const motion of planMotions(events, previousPending)) {
        const shot = before.get(motion.cardId);
        if (shot) flyCard(motion, shot, name);
    }
}

function flyCard(motion: Motion, { rect, clone, label }: CardShot, name: (id: string) => string) {
    const discarded = motion.kind === 'discard';
    const reduced = reducedMotion();
    const destination = discarded ? document.querySelector('.discardghost') : findCard(motion.cardId);
    const end = destination?.getBoundingClientRect();
    const hidden = !discarded && !reduced && destination instanceof HTMLElement ? destination : null;

    const overlay = document.createElement('div');
    overlay.className = `card-motion card-motion-${motion.kind}`;
    overlay.setAttribute('role', 'status');
    overlay.setAttribute('aria-live', 'polite');

    const caption = document.createElement('span');
    caption.className = 'card-motion-caption';
    caption.textContent = discarded
        ? `Discarded: ${label} · ${name(motion.from)}`
        : `${motion.kind === 'swap' ? 'Swapped' : 'Stolen'}: ${label} → ${name(motion.to ?? '')}`;

    clone.removeAttribute('data-card-id');
    clone.removeAttribute('tabindex');
    clone.setAttribute('aria-hidden', 'true');
    clone.classList.remove('selectable', 'straight-card');
    Object.assign(clone.style, {
        width: '100%',
        height: '100%',
        margin: '0',
        transform: 'none',
        visibility: 'visible',
    });

    // A discarded card is shown large enough to read before it leaves.
    const width = discarded ? 108 : rect.width;
    const height = (width * rect.height) / rect.width;
    const left = discarded
        ? Math.max(12, Math.min(innerWidth - width - 12, rect.left + rect.width / 2 - width / 2))
        : rect.left;
    const top = discarded ? Math.max(42, Math.min(innerHeight - height - 58, rect.top - 24)) : rect.top;
    Object.assign(overlay.style, { left: `${left}px`, top: `${top}px`, width: `${width}px`, height: `${height}px` });
    overlay.append(clone, caption);
    document.body.appendChild(overlay);
    if (hidden) hidden.style.visibility = 'hidden';

    const duration = discarded ? 2300 : 1150;
    let animation: Animation | undefined;
    if (!reduced && end) {
        const dx = end.left - left;
        const dy = end.top - top;
        const final = `translate(${dx}px, ${dy}px) scale(${end.width / width}, ${end.height / height})`;
        const frames = discarded
            ? [
                  { transform: 'scale(.92)', opacity: 0, offset: 0 },
                  { transform: 'scale(1)', opacity: 1, offset: 0.12 },
                  { transform: 'scale(1)', opacity: 1, offset: 0.7 },
                  { transform: final, opacity: 0, offset: 1 },
              ]
            : [
                  { transform: 'translate(0, 0) scale(1)', offset: 0 },
                  {
                      transform: `translate(${dx * 0.45 + motion.direction * 28}px, ${dy * 0.45 - 35}px) scale(1.2) rotate(${motion.direction * 7}deg)`,
                      offset: 0.5,
                  },
                  { transform: final, offset: 1 },
              ];
        animation = overlay.animate(frames, { duration, easing: 'ease-in-out', fill: 'both' });
    }

    setTimeout(() => {
        animation?.cancel();
        overlay.remove();
        if (hidden) hidden.style.visibility = '';
    }, duration);
}

/** Riffles a few card backs from the discard pile into the deck when it is reshuffled. */
export function playShuffle() {
    const deck = document.querySelector<HTMLElement>('#centerRow .pile .card.back');
    const discard = document.querySelector('.discardghost');
    if (!deck || !discard || document.hidden) return;

    const label = document.createElement('span');
    label.className = 'shuffle-label';
    label.setAttribute('role', 'status');
    label.textContent = reducedMotion() ? 'Deck reshuffled' : 'Shuffling…';
    deck.parentElement?.appendChild(label);

    const cards: HTMLElement[] = [];
    if (!reducedMotion()) {
        const start = discard.getBoundingClientRect();
        const end = deck.getBoundingClientRect();
        const dx = start.left - end.left;
        const dy = start.top - end.top;
        for (let i = 0; i < 6; i++) {
            const card = document.createElement('div');
            card.className = 'card back shuffle-card';
            card.setAttribute('aria-hidden', 'true');
            Object.assign(card.style, {
                left: `${end.left}px`,
                top: `${end.top}px`,
                width: `${end.width}px`,
                height: `${end.height}px`,
            });
            document.body.appendChild(card);
            cards.push(card);
            const side = i % 2 ? 1 : -1;
            card.animate(
                [
                    { transform: `translate(${dx}px, ${dy}px) rotate(${i * 3 - 8}deg)`, opacity: 0 },
                    { transform: `translate(${dx}px, ${dy - 12}px) rotate(${i * 3 - 8}deg)`, opacity: 1, offset: 0.12 },
                    { transform: 'translate(0, -18px) rotate(0deg)', opacity: 1, offset: 0.46 },
                    {
                        transform: `translate(${side * end.width * 0.65}px, -26px) rotate(${side * 18}deg)`,
                        opacity: 1,
                        offset: 0.64,
                    },
                    { transform: `translate(${side * 8}px, -8px) rotate(${side * 4}deg)`, opacity: 1, offset: 0.82 },
                    { transform: 'translate(0, 0) rotate(0deg)', opacity: 0 },
                ],
                { duration: 1050, delay: i * 55, easing: 'ease-in-out', fill: 'both' },
            );
        }
    }

    setTimeout(() => {
        cards.forEach((card) => card.remove());
        label.remove();
    }, 1600);
}

/** Throws the action card being played at the chosen player. */
export function throwActionCard(playerId: string) {
    if (reducedMotion()) return;
    const source = document.querySelector<HTMLElement>('#turnInfo .pending-card-preview');
    const target = document.querySelector<HTMLElement>(`[data-player-id="${CSS.escape(playerId)}"]`);
    if (!source || !target) return;

    const start = source.getBoundingClientRect();
    const end = target.getBoundingClientRect();
    const flying = source.cloneNode(true) as HTMLElement;
    flying.classList.remove('pending-card-preview');
    flying.classList.add('action-card-flight');
    Object.assign(flying.style, {
        left: `${start.left}px`,
        top: `${start.top}px`,
        width: `${start.width}px`,
        height: `${start.height}px`,
    });
    document.body.appendChild(flying);

    const dx = end.left + end.width / 2 - (start.left + start.width / 2);
    const dy = end.top + end.height / 2 - (start.top + start.height / 2);
    const animation = flying.animate(
        [
            { transform: 'translate(0, 0) rotate(0) scale(1)', opacity: 1 },
            {
                transform: `translate(${dx * 0.48}px, ${dy * 0.48 - 36}px) rotate(7deg) scale(1.12)`,
                opacity: 1,
                offset: 0.55,
            },
            { transform: `translate(${dx}px, ${dy}px) rotate(-3deg) scale(.72)`, opacity: 0.15 },
        ],
        { duration: 620, easing: 'cubic-bezier(.2,.8,.25,1)', fill: 'forwards' },
    );
    animation.onfinish = () => {
        flying.remove();
        const landed = document.querySelector<HTMLElement>(`[data-player-id="${CSS.escape(playerId)}"]`);
        landed?.classList.add('action-card-landed');
        setTimeout(() => landed?.classList.remove('action-card-landed'), 650);
    };
}

export function playOutcome(target: HTMLElement | null, type: string) {
    if (!target || document.hidden || reducedMotion()) return;
    if (type === 'PLAYER_BUSTED') {
        target.animate(
            [
                { translate: '0px' },
                { translate: '-5px', offset: 0.16 },
                { translate: '4px', offset: 0.36 },
                { translate: '-2px', offset: 0.58 },
                { translate: '1px', offset: 0.78 },
                { translate: '0px' },
            ],
            { duration: 310, easing: 'ease-out' },
        );
        target.animate([{ backgroundColor: 'rgba(202, 39, 50, 0.6)' }, {}], { duration: 460, easing: 'ease-out' });
        return;
    }
    if (type === 'OPEN_7_ACHIEVED' || type === 'GAME_ENDED') celebrate(target);
}

/** Bursts confetti from the middle of `target`. */
export function celebrate(target: HTMLElement | null) {
    if (!target || document.hidden || reducedMotion()) return;
    const rect = target.getBoundingClientRect();
    const colors = ['#fff2af', '#ffc455', '#55efba'];
    const count = 48;
    for (let i = 0; i < count; i++) {
        const chip = document.createElement('i');
        const angle = (i * 2 * Math.PI) / count;
        const radius = 230 * (0.55 + Math.random() * 0.65);
        chip.className = 'table-spark';
        chip.style.left = rect.left + rect.width / 2 + 'px';
        chip.style.top = rect.top + rect.height / 2 + 'px';
        chip.style.background = colors[i % colors.length];
        document.body.append(chip);
        const x = Math.cos(angle) * radius;
        const y = Math.sin(angle) * radius - 55;
        const flight = chip.animate(
            [
                { transform: 'scale(0)' },
                { transform: `translate(${x * 0.8}px,${y}px) rotate(140deg)`, opacity: 1, offset: 0.46 },
                { transform: `translate(${x}px,${y + 115}px) rotateX(280deg) rotate(330deg)`, opacity: 0 },
            ],
            { duration: 1050 + Math.random() * 240, easing: 'ease-out' },
        );
        flight.onfinish = () => chip.remove();
    }
}

function revealCards(before: Map<number, CardShot>) {
    if (reducedMotion()) return;
    const fresh = tableCards().filter((card) => !before.has(Number(card.dataset.cardId)));
    if (!fresh.length) return;

    document.getElementById('drawPile')?.animate(
        [
            { rotate: '0deg', scale: 1 },
            { rotate: '-5deg', scale: 0.94, offset: 0.38 },
            { rotate: '2deg', scale: 1.025, offset: 0.76 },
            { rotate: '0deg', scale: 1 },
        ],
        { duration: 245, easing: 'ease-out' },
    );

    // Keep the reveal inside the hand, even in a clipped opponent tile.
    fresh.forEach((card, index) => {
        const pose = (angle: number, scale: number, roll: number, back: number) => ({
            transform: `perspective(460px) rotateZ(${roll}deg) rotateY(${angle}deg) scale(${scale})`,
            '--back-opacity': String(back),
        });
        card.animate(
            [
                { ...pose(180, 0.76, -5, 1), opacity: 0, easing: 'ease-out' },
                { ...pose(158, 0.96, -3, 1), opacity: 1, offset: 0.21, easing: 'ease-in' },
                { ...pose(90, 1.04, -1, 1), offset: 0.45 },
                { ...pose(90, 1.04, -1, 0), offset: 0.45, easing: 'ease-out' },
                { ...pose(-7, 1.045, 1, 0), offset: 0.78, easing: 'ease-in-out' },
                pose(0, 1, 0, 0),
            ],
            { duration: 360, delay: 35 + index * 42, fill: 'backwards' },
        );
    });
}
