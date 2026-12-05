import type { CSSProperties } from 'react';

import Layout from '../components/Layout';
import { CARD_ART, CARD_BACK, cardSrcSet } from '../lib/cards';

/** Every width the game draws a card at, from the card being played on desktop down to opponents' cards on phones. */
const SIZES: [number, string][] = [
    [84, 'Desktop · card being played'],
    [68, 'Desktop · your cards and the deck'],
    [52, 'Desktop · opponents’ cards'],
    [52, 'Phone · card being played'],
    [45, 'Phone · your cards'],
    [38, 'Phone · opponents’ cards'],
];

// Vengeance 1–12 reuse the classic number art, so each picture appears once.
const ART = [
    CARD_BACK,
    ...new Set(
        Object.entries(CARD_ART)
            .filter(([rule]) => !/^VENGEANCE_\d+$/.test(rule))
            .map(([, src]) => src),
    ),
];

function Card({ src, width }: { src: string; width: number }) {
    return (
        <div className="card has-art" style={{ '--w': `${width}px` } as CSSProperties}>
            <img
                className="card-art"
                src={src}
                srcSet={cardSrcSet(src)}
                sizes={`${width}px`}
                alt=""
                draggable={false}
            />
        </div>
    );
}

export default function Cards() {
    return (
        <Layout title="Card test">
            <div className="card-test">
                <h2>Card test</h2>
                <p className="muted">Every card at each size the game draws it.</p>
                {SIZES.map(([width, label]) => (
                    <section key={label}>
                        <h3>
                            {width}px · {label}
                        </h3>
                        <div className="card-test-cards">
                            {ART.map((src) => (
                                <Card key={src} src={src} width={width} />
                            ))}
                        </div>
                    </section>
                ))}
            </div>
        </Layout>
    );
}
