import type { Mode } from '../types';

export interface RoomOptions {
    mode: Mode;
    target_score: number;
    straight_mode: boolean;
    brutal_mode: boolean;
    allow_negative_scores: boolean;
    open7_penalty: boolean;
    public: boolean;
}

export const DEFAULT_OPTIONS: RoomOptions = {
    mode: 'CLASSIC',
    target_score: 200,
    straight_mode: false,
    brutal_mode: false,
    allow_negative_scores: false,
    open7_penalty: false,
    public: false,
};

interface Props {
    options: RoomOptions;
    onChange: (options: RoomOptions) => void;
    errors?: Record<string, string>;
    /** Offers the public/private switch, which only online rooms have. */
    visibility?: boolean;
}

/** The game mode and its variants, shared by the create-room form and the lobby's host settings. */
export default function ModeOptions({ options, onChange, errors = {}, visibility = true }: Props) {
    const set = <K extends keyof RoomOptions>(key: K, value: RoomOptions[K]) => onChange({ ...options, [key]: value });
    const toggle = (
        key: 'straight_mode' | 'brutal_mode' | 'allow_negative_scores' | 'open7_penalty' | 'public',
        label: string,
        hint?: string,
    ) => (
        <label className="opt">
            <input type="checkbox" checked={options[key]} onChange={(event) => set(key, event.target.checked)} />{' '}
            {label} {hint && <small>{hint}</small>}
        </label>
    );

    return (
        <>
            <div className="modes">
                {(['CLASSIC', 'VENGEANCE', 'MIXED'] as const).map((mode) => (
                    <label key={mode} className="mode">
                        <input
                            type="radio"
                            name="mode"
                            checked={options.mode === mode}
                            onChange={() => set('mode', mode)}
                        />
                        <span>{mode.charAt(0) + mode.slice(1).toLowerCase()}</span>
                    </label>
                ))}
            </div>
            <div className="options">
                {options.mode === 'CLASSIC' && toggle('straight_mode', 'Straight Mode', '5+ consecutive numbers: +10')}
                {options.mode === 'VENGEANCE' && toggle('brutal_mode', 'Brutal Mode')}
                {options.mode === 'MIXED' && (
                    <>
                        {toggle('allow_negative_scores', 'Allow negative scores')}
                        {toggle('open7_penalty', 'Open 7 penalty')}
                    </>
                )}
            </div>
            <label className="field">
                Target score
                <input
                    type="number"
                    min={50}
                    max={1000}
                    step={10}
                    value={options.target_score}
                    onChange={(event) => set('target_score', Number(event.target.value))}
                />
            </label>
            {errors.target_score && <p className="error">{errors.target_score}</p>}
            {visibility && (
                <div className="public-option">
                    {toggle('public', 'Public room')}
                    <small>Listed in the lobby so anyone can join. Private rooms are joined by link.</small>
                </div>
            )}
        </>
    );
}
