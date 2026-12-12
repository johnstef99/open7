import { useEffect, useRef, useState } from 'react';
import { CARD_ART } from '../lib/cards';
import { playOutcome } from '../lib/motion';
import { playEventSound } from '../lib/sound';

const deck = Array.from({ length: 13 }, (_, n) => Array<number>(Math.max(n, 1)).fill(n)).flat();

function draw(hand: number[]) {
    const remaining = deck.slice();
    for (const n of hand) remaining.splice(remaining.indexOf(n), 1);
    return remaining[Math.floor(Math.random() * remaining.length)];
}

export default function PracticeHand() {
    const [hand, setHand] = useState([4, 7, 11]);
    const [banked, setBanked] = useState(false);
    const fan = useRef<HTMLDivElement>(null);
    const busted = new Set(hand).size !== hand.length;
    const seven = !busted && hand.length === 7;
    const points = hand.reduce((sum, n) => sum + n, seven ? 15 : 0);
    const done = busted || banked || seven;
    const actions = useRef<HTMLDivElement>(null);
    const settled = useRef(done);

    // Swapping Hit/Stay for Deal again unmounts the focused button, so hand focus to the new primary action.
    useEffect(() => {
        if (settled.current === done) return;
        settled.current = done;
        if (document.activeElement === document.body)
            actions.current?.querySelector('button')?.focus({ preventScroll: true });
    }, [done]);

    function hit() {
        const n = draw(hand);
        setHand([...hand, n]);
        playEventSound({ type: 'CARD_DRAWN' });
        const outcome = hand.includes(n) ? 'PLAYER_BUSTED' : hand.length === 6 ? 'OPEN_7_ACHIEVED' : 'NUMBER_ADDED';
        playEventSound({ type: outcome, value: n });
        if (outcome !== 'NUMBER_ADDED') playOutcome(fan.current, outcome);
    }
    function stay() {
        setBanked(true);
        playEventSound({ type: 'PLAYER_STAYED' });
    }
    function reset() {
        const first = draw([]);
        setHand([first]);
        setBanked(false);
        playEventSound({ type: 'CARD_DRAWN' });
    }
    return (
        <section className="practice">
            <strong>Practice · Numbers only</strong>
            <h2>{busted ? 'Busted!' : seven ? 'Open 7!' : banked ? 'Banked!' : 'Push your luck'}</h2>
            <div className="practice-fan" ref={fan}>
                {hand.map((n, i) => {
                    const offset = i - (hand.length - 1) / 2;
                    return (
                        <div
                            key={i + '-' + n}
                            style={{
                                transform: `translateX(${offset * Math.min(52, 195 / hand.length)}%) rotate(${offset * 10}deg)`,
                            }}
                        >
                            <img
                                className={busted && n === hand.at(-1) ? 'duplicate' : ''}
                                src={CARD_ART['CLASSIC_' + n]}
                                alt={String(n)}
                                draggable={false}
                            />
                        </div>
                    );
                })}
            </div>
            <div role="status">
                <b>
                    {busted ? 0 : points} pts · {new Set(hand).size}/7
                </b>
                <p>
                    {busted
                        ? `Two ${hand.at(-1)}s! You lose this hand.`
                        : seven
                          ? 'Seven unique cards earned you 15 extra points.'
                          : banked
                            ? 'You kept your points. Try for seven!'
                            : 'Hit to draw. Stay to bank. A repeat loses it all.'}
                </p>
            </div>
            <div className="practice-actions" ref={actions}>
                {done ? (
                    <button type="button" className="primary" onClick={reset}>
                        Deal again
                    </button>
                ) : (
                    <>
                        <button type="button" className="primary" onClick={hit}>
                            Hit
                        </button>
                        <button type="button" onClick={stay}>
                            Stay
                        </button>
                    </>
                )}
            </div>
        </section>
    );
}
