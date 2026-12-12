import type { GameEvent } from '../types';

const STORAGE_KEY = 'open7.sound.v1';

let context: AudioContext | null = null;
let enabled = readEnabled();

function readEnabled(): boolean {
    try {
        return localStorage.getItem(STORAGE_KEY) !== 'off';
    } catch {
        return true;
    }
}

export function soundEnabled(): boolean {
    return enabled;
}

export function setSoundEnabled(value: boolean): void {
    enabled = value;
    try {
        localStorage.setItem(STORAGE_KEY, value ? 'on' : 'off');
    } catch {
        // Private browsing; keep the choice for this visit only...
    }
    if (value) {
        unlockAudio();
        tone(660, 0, 0.12, 0.025);
    } else if (context?.state === 'running') {
        void context.suspend();
    }
}

/** Browsers only allow audio after a user gesture. */
export function unlockAudio(): void {
    if (!enabled || typeof window === 'undefined' || !('AudioContext' in window)) return;
    context ??= new AudioContext();
    if (context.state === 'suspended') void context.resume().catch(() => {});
}

function ready(): AudioContext | null {
    if (!enabled || document.hidden || !context || context.state !== 'running') return null;
    return context;
}

export function tone(
    frequency: number,
    delay: number,
    duration: number,
    volume: number,
    type: OscillatorType = 'sine',
) {
    const audio = ready();
    if (!audio) return;
    const start = audio.currentTime + delay;
    const oscillator = audio.createOscillator();
    const gain = audio.createGain();
    oscillator.type = type;
    oscillator.frequency.setValueAtTime(frequency, start);
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.exponentialRampToValueAtTime(volume, start + 0.015);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + duration);
    oscillator.connect(gain).connect(audio.destination);
    oscillator.start(start);
    oscillator.stop(start + duration + 0.02);
}

function noiseBurst(delay: number, duration: number, volume: number, filterFrequency: number) {
    const audio = ready();
    if (!audio) return;
    const start = audio.currentTime + delay;
    const frames = Math.ceil(audio.sampleRate * duration);
    const buffer = audio.createBuffer(1, frames, audio.sampleRate);
    const samples = buffer.getChannelData(0);
    for (let i = 0; i < frames; i++) samples[i] = (Math.random() * 2 - 1) * (1 - i / frames);
    const source = audio.createBufferSource();
    const filter = audio.createBiquadFilter();
    const gain = audio.createGain();
    source.buffer = buffer;
    filter.type = 'highpass';
    filter.frequency.value = filterFrequency;
    gain.gain.value = volume;
    source.connect(filter).connect(gain).connect(audio.destination);
    source.start(start);
}

export function playYourTurn() {
    tone(659, 0, 0.15, 0.018);
    tone(880, 0.12, 0.22, 0.018);
}

export function playReaction() {
    tone(720, 0, 0.12, 0.018);
    tone(920, 0.09, 0.16, 0.014);
}

export function playEventSound(event: GameEvent) {
    const ruleId = typeof event.ruleId === 'string' ? event.ruleId : '';

    switch (event.type) {
        case 'CARD_DRAWN':
            if (event.reshuffled) {
                [0, 0.14, 0.28, 0.48, 0.64].forEach((delay) => noiseBurst(delay, 0.12, 0.025, 1300));
                tone(520, 0.9, 0.16, 0.018, 'triangle');
            } else {
                noiseBurst(0, 0.09, 0.025, 1800);
                tone(300, 0.035, 0.08, 0.012, 'triangle');
            }
            return;
        case 'NUMBER_ADDED':
            tone(360 + Number(event.value) * 28, 0.06, 0.18, 0.018, 'triangle');
            return;
        case 'PLAYER_FROZEN':
            noiseBurst(0, 0.28, 0.026, 5200);
            [1568, 2093, 2637].forEach((hz, i) => tone(hz, i * 0.055, 0.4, 0.012));
            return;
        case 'CARD_TRANSFERRED':
        case 'CARD_SWAPPED':
            noiseBurst(0, 0.17, 0.025, 1100);
            tone(392, 0, 0.13, 0.022, 'triangle');
            tone(784, 0.1, 0.2, 0.016, 'triangle');
            return;
        case 'PLAYER_STAYED':
            [784, 988, 1568].forEach((hz, i) => tone(hz, i * 0.065, 0.26, 0.018));
            return;
        case 'ROUND_SCORE_APPLIED':
            [523, 784].forEach((frequency, i) => tone(frequency, i * 0.09, 0.22, 0.018));
            return;
        case 'GAME_ENDED':
        case 'ROUND_STARTED':
            [392, 523, 659, 784, 1047].forEach((frequency, i) => tone(frequency, i * 0.1, 0.3, 0.022, 'triangle'));
            return;
        case 'OPEN_7_ACHIEVED':
            [523, 659, 784, 1047].forEach((frequency, i) => tone(frequency, i * 0.075, 0.34, 0.035, 'triangle'));
            return;
        case 'PLAYER_BUSTED':
            noiseBurst(0, 0.07, 0.022, 750);
            tone(220, 0, 0.15, 0.035, 'triangle');
            tone(147, 0.08, 0.19, 0.032, 'triangle');
            tone(82, 0.16, 0.32, 0.04, 'triangle');
            return;
        case 'SECOND_CHANCE_USED':
            noiseBurst(0, 0.18, 0.018, 900);
            tone(620, 0, 0.16, 0.022, 'triangle');
            tone(360, 0.1, 0.26, 0.025, 'triangle');
            return;
        case 'MODIFIER_ADDED':
            [330, 440, 554].forEach((frequency, i) => tone(frequency, i * 0.06, 0.2, 0.02, 'triangle'));
            return;
        case 'ACTION_DRAWN':
            if (ruleId.startsWith('VENGEANCE')) {
                [330, 440, 554].forEach((frequency, i) => tone(frequency, i * 0.06, 0.2, 0.02, 'triangle'));
            } else if (ruleId === 'CLASSIC_FREEZE') {
                tone(1180, 0, 0.28, 0.022);
                tone(1760, 0.07, 0.35, 0.016, 'triangle');
            } else if (ruleId === 'CLASSIC_SECOND_CHANCE') {
                tone(440, 0, 0.22, 0.025);
                tone(660, 0.1, 0.3, 0.025);
            } else if (ruleId === 'CLASSIC_FLIP_THREE') {
                [360, 450, 560].forEach((frequency, i) => tone(frequency, i * 0.085, 0.15, 0.025, 'triangle'));
            }
    }
}
