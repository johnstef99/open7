import { Link } from '@inertiajs/react';
import { useEcho, useEchoPresence } from '@laravel/echo-react';
import { useEffect, useRef, useState } from 'react';

import { type SignalEvent, VOICE_OFF, VoiceCall, type VoiceState } from '../lib/voice';

type Friend = { id: string; name: string };

export interface Voice {
    state: VoiceState;
    /** Friends in this room's voice chat, whether or not you've joined. */
    friendsInVoice: Set<string>;
    join: () => void;
    leave: () => void;
    toggleMute: () => void;
    playAudio: () => void;
}

/** Voice chat with friends in the room. */
export function useVoice(code: string, you: string, friends: Friend[], initiallyInVoice: string[]): Voice {
    const [state, setState] = useState<VoiceState>(VOICE_OFF);
    const [inVoice, setInVoice] = useState(() => new Set(initiallyInVoice));
    const call = useRef<VoiceCall | null>(null);
    const friendIds = new Set(friends.map((friend) => friend.id));

    useEffect(() => {
        const voice = new VoiceCall(code, you, setState, (userIds) => setInVoice(new Set(userIds)));
        call.current = voice;
        const leave = () => voice.leave();
        window.addEventListener('pagehide', leave);
        return () => {
            window.removeEventListener('pagehide', leave);
            voice.leave();
            call.current = null;
        };
    }, [code, you]);

    useEcho<SignalEvent>(`users.${you}`, 'voice-signal', (event) => call.current?.receive(event), [code, you]);
    useEcho<{ room: string; peer: string }>(
        `users.${you}`,
        'voice-replaced',
        ({ room, peer }) => call.current?.replaced(room, peer),
        [code, you],
    );
    useEcho<{ userId: string }>(`users.${you}`, 'voice-hangup', ({ userId }) => call.current?.cutOff(userId), [
        code,
        you,
    ]);
    const { channel } = useEchoPresence<{ userId: string; inVoice: boolean }>(
        `rooms.${code}`,
        'voice',
        ({ userId, inVoice: joined }) => {
            setInVoice((current) => {
                const next = new Set(current);
                if (joined) next.add(userId);
                else next.delete(userId);
                return next;
            });
            call.current?.roomChanged(userId, joined);
        },
        [code],
    );

    useEffect(() => {
        channel()?.leaving(({ id }: { id: string }) => {
            setInVoice((current) => {
                const next = new Set(current);
                next.delete(id);
                return next;
            });
            call.current?.disappeared(id);
        });
    }, [channel]);

    return {
        state,
        friendsInVoice: new Set([...inVoice].filter((id) => friendIds.has(id))),
        join: () => void call.current?.join(),
        leave: () => call.current?.leave(),
        toggleMute: () => call.current?.toggleMute(),
        playAudio: () => call.current?.playAudio(),
    };
}

export function VoiceDock({ voice, friends }: { voice: Voice; friends: Friend[] }) {
    const { state, friendsInVoice } = voice;
    const [open, setOpen] = useState(false);
    const name = (id: string) => friends.find((friend) => friend.id === id)?.name ?? 'Friend';
    const on = state.status === 'on';

    useEffect(() => {
        if (state.message || state.audioBlocked) setOpen(true);
    }, [state.message, state.audioBlocked]);

    const waiting = [...friendsInVoice].filter((id) => !state.peers[id]);
    const label = on ? (state.muted ? 'Voice chat, muted' : 'Voice chat, on') : 'Voice chat';

    return (
        <div className="voice-dock">
            {open && (
                <div className="voice-panel" role="dialog" aria-label="Voice chat">
                    <div className="voice-head">
                        <strong>Voice with friends</strong>
                        <button type="button" className="voice-close" aria-label="Close" onClick={() => setOpen(false)}>
                            ×
                        </button>
                    </div>

                    {(on || waiting.length > 0) && (
                        <ul className="voice-people">
                            {on && (
                                <li className={state.speaking ? 'speaking' : ''}>
                                    <span className="voice-dot" aria-hidden="true" />
                                    You{state.muted && <span className="muted"> · muted</span>}
                                </li>
                            )}
                            {Object.entries(state.peers).map(([id, peer]) => (
                                <li key={id} className={peer.speaking ? 'speaking' : ''}>
                                    <span className="voice-dot" aria-hidden="true" />
                                    {name(id)}
                                    {peer.muted && <span className="muted"> · muted</span>}
                                    {peer.state === 'connecting' && <span className="muted"> · connecting…</span>}
                                    {peer.state === 'failed' && <span className="voice-failed"> · can’t connect</span>}
                                </li>
                            ))}
                            {waiting.map((id) => (
                                <li key={id} className="voice-waiting">
                                    <span className="voice-dot" aria-hidden="true" />
                                    {name(id)} <span className="muted">· in voice</span>
                                </li>
                            ))}
                        </ul>
                    )}

                    {state.message && (
                        <p className="voice-message" role="status">
                            {state.message}
                        </p>
                    )}

                    {state.audioBlocked && (
                        <button type="button" className="primary" onClick={voice.playAudio}>
                            Tap to hear your friends
                        </button>
                    )}

                    {on ? (
                        <div className="voice-actions">
                            <button type="button" aria-pressed={state.muted} onClick={voice.toggleMute}>
                                {state.muted ? 'Unmute' : 'Mute'}
                            </button>
                            <button type="button" onClick={() => voice.leave()}>
                                Leave voice
                            </button>
                        </div>
                    ) : friends.length === 0 ? (
                        <p className="muted voice-note">
                            Voice only connects friends. <Link href="/friends">Add friends</Link> to talk while you
                            play.
                        </p>
                    ) : (
                        <>
                            {state.status === 'joining' ? (
                                <button type="button" onClick={() => voice.leave()}>
                                    Cancel
                                </button>
                            ) : (
                                <button type="button" className="primary" onClick={voice.join}>
                                    Join voice
                                </button>
                            )}
                            <p className="muted voice-note">
                                Only your friends in this room can hear you. Audio goes straight between your browsers
                                and is never recorded.
                            </p>
                        </>
                    )}
                </div>
            )}

            <button
                type="button"
                className={['voice-toggle', on && 'on', state.muted && 'muted', state.speaking && 'speaking']
                    .filter(Boolean)
                    .join(' ')}
                aria-label={label}
                aria-expanded={open}
                onClick={() => setOpen(!open)}
            >
                <MicIcon muted={on && state.muted} />
                {!on && friendsInVoice.size > 0 && <span className="voice-count">{friendsInVoice.size}</span>}
            </button>
        </div>
    );
}

function MicIcon({ muted }: { muted: boolean }) {
    return (
        <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" fill="none" stroke="currentColor">
            <rect x="9" y="3" width="6" height="11" rx="3" strokeWidth="2" />
            <path d="M5 11a7 7 0 0 0 14 0M12 18v3" strokeWidth="2" strokeLinecap="round" />
            {muted && <path d="M4 4l16 16" strokeWidth="2.2" strokeLinecap="round" />}
        </svg>
    );
}

/** A small mic beside a player's name while they're talking with you. */
export function VoiceTag({ voice, id, you }: { voice: Voice; id: string; you: string }) {
    const { state } = voice;
    const peer =
        id === you
            ? state.status === 'on'
                ? { muted: state.muted, speaking: state.speaking }
                : null
            : state.peers[id];
    const inVoice = peer ?? (voice.friendsInVoice.has(id) ? { muted: false, speaking: false } : null);
    if (!inVoice) return null;

    return (
        <span
            className={['voice-tag', inVoice.speaking && 'speaking', inVoice.muted && 'muted']
                .filter(Boolean)
                .join(' ')}
            title={inVoice.muted ? 'In voice, muted' : 'In voice'}
        >
            <MicIcon muted={inVoice.muted} />
        </span>
    );
}
