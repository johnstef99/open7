import { CARD_ART, CARD_BACK, NUMBER_COLORS, cardFace, cardSrcSet, cardValue } from '../lib/cards';
import type { Card } from '../types';

interface Props {
    card: Card;
    small?: boolean;
    faceDown?: boolean;
    className?: string;
    onSelect?: () => void;
}

export default function CardView({ card, small = false, faceDown = false, className = '', onSelect }: Props) {
    const { face, sub } = cardFace(card.ruleId);
    const value = cardValue(card.ruleId);
    const art = faceDown ? CARD_BACK : CARD_ART[card.ruleId];
    const color =
        value !== null && card.ruleId !== 'VENGEANCE_ZERO' ? NUMBER_COLORS[value % NUMBER_COLORS.length] : undefined;

    const classes = [
        'card',
        small && 'small',
        card.category,
        card.category === 'ACTION' ? `act-${card.ruleId}` : `r-${card.ruleId}`,
        art && 'has-art',
        onSelect && 'selectable',
        className,
    ]
        .filter(Boolean)
        .join(' ');

    const label = faceDown ? 'Busted card — out of play' : [face, sub].filter(Boolean).join(' — ');

    return (
        <div
            className={classes}
            data-card-id={card.id}
            style={color ? ({ '--numcolor': color } as React.CSSProperties) : undefined}
            role={onSelect ? 'button' : 'img'}
            aria-label={onSelect ? `Select ${label}` : label}
            tabIndex={onSelect ? 0 : undefined}
            onClick={onSelect}
            onKeyDown={(event) => {
                if (onSelect && (event.key === 'Enter' || event.key === ' ')) {
                    event.preventDefault();
                    onSelect();
                }
            }}
        >
            {art && (
                <img
                    className="card-art"
                    src={art}
                    srcSet={cardSrcSet(art)}
                    sizes={small ? '52px' : '84px'}
                    alt=""
                    draggable={false}
                />
            )}
            {!faceDown && (
                <>
                    <span className="face" style={color && card.category === 'NUMBER' ? { color } : undefined}>
                        {face}
                    </span>
                    {sub && <span className="sub">{sub}</span>}
                </>
            )}
        </div>
    );
}
