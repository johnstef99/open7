import { useEffect, useState } from 'react';

const STORAGE_KEY = 'open7.themeColor.v1';
const DEFAULT_COLOR = '#1b7a5b';
const PRESETS = [
    ['Classic', '#1b7a5b'],
    ['Ocean', '#285fa8'],
    ['Royal', '#713c91'],
    ['Ember', '#9a4b32'],
] as const;

function shade(hex: string, amount: number): string {
    const value = Number.parseInt(hex.slice(1), 16);
    const channel = (shift: number) => Math.max(0, Math.min(255, ((value >> shift) & 255) + amount));
    return `#${[channel(16), channel(8), channel(0)].map((part) => part.toString(16).padStart(2, '0')).join('')}`;
}

export function savedTheme(): string {
    try {
        return localStorage.getItem(STORAGE_KEY) ?? DEFAULT_COLOR;
    } catch {
        return DEFAULT_COLOR;
    }
}

/** The header's top edge as it renders: its #061c1c at 84% opacity over the felt. */
function headerColor(felt: string): string {
    const value = Number.parseInt(felt.slice(1), 16);
    const channel = (shift: number, header: number) => Math.round(header * 0.84 + ((value >> shift) & 255) * 0.16);
    return `#${[channel(16, 0x06), channel(8, 0x1c), channel(0, 0x1c)].map((part) => part.toString(16).padStart(2, '0')).join('')}`;
}

/** Paints the felt in the chosen color. */
export function applyTheme(color: string, persist = true): string {
    const valid = /^#[0-9a-f]{6}$/i.test(color) ? color.toLowerCase() : DEFAULT_COLOR;
    const root = document.documentElement.style;
    root.setProperty('--felt-a', valid);
    root.setProperty('--felt-b', shade(valid, -30));
    root.setProperty('--felt-edge', shade(valid, -58));
    // Android paints its status bar in theme-color, so it matches the header below it.
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', headerColor(shade(valid, -30)));
    if (persist) {
        try {
            localStorage.setItem(STORAGE_KEY, valid);
        } catch {
            // The theme still applies for this visit...
        }
    }
    return valid;
}

export default function ThemeMenu({ onClose }: { onClose: () => void }) {
    const [color, setColor] = useState(DEFAULT_COLOR);

    useEffect(() => setColor(savedTheme()), []);

    const choose = (value: string) => setColor(applyTheme(value));

    return (
        <section className="theme-menu" aria-label="Choose a background theme">
            <div className="theme-menu-heading">
                <strong>Table theme</strong>
                <button type="button" aria-label="Close theme menu" onClick={onClose}>
                    ✕
                </button>
            </div>
            <div className="theme-presets" role="group" aria-label="Theme presets">
                {PRESETS.map(([name, value]) => (
                    <button
                        key={value}
                        aria-pressed={color === value}
                        className={`theme-swatch ${color === value ? 'active' : ''}`}
                        type="button"
                        style={{ '--swatch': value } as React.CSSProperties}
                        onClick={() => choose(value)}
                    >
                        <span>{name}</span>
                    </button>
                ))}
            </div>
            <label className="theme-custom">
                <span>Custom color</span>
                <input type="color" value={color} onChange={(event) => choose(event.target.value)} />
            </label>
            <button className="theme-reset" type="button" onClick={() => choose(DEFAULT_COLOR)}>
                Reset to classic
            </button>
        </section>
    );
}
