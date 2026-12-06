import { send } from './http';

/** What the server relays between two voice tabs. */
export type Signal =
    | { type: 'offer' | 'answer'; sdp: string }
    | { type: 'candidates'; candidates: RTCIceCandidateInit[] }
    | { type: 'mute'; muted: boolean };

export interface SignalEvent {
    room: string;
    userId: string;
    from: string;
    to: string;
    signal: Signal;
}

export type PeerState = 'connecting' | 'connected' | 'failed';

export interface VoicePeer {
    state: PeerState;
    muted: boolean;
    speaking: boolean;
}

export interface VoiceState {
    status: 'off' | 'joining' | 'on';
    muted: boolean;
    speaking: boolean;
    message: string;
    /** Friends this tab is talking with, by user id. */
    peers: Record<string, VoicePeer>;
    /** The browser blocked autoplay, so a tap must start the friends' audio. */
    audioBlocked: boolean;
    hasRelay: boolean;
}

export const VOICE_OFF: VoiceState = {
    status: 'off',
    muted: false,
    speaking: false,
    message: '',
    peers: {},
    audioBlocked: false,
    hasRelay: false,
};

const HEARTBEAT_MS = 15_000;
const SPEAKING_POLL_MS = 120;
const SPEAKING_LEVEL = 0.035;
const MAX_CANDIDATES_PER_SIGNAL = 16;
const STALE_AFTER_MS = 10_000;
/** The server forgets a tab 45 seconds after its last heartbeat, so the microphone stops by then too. */
const LEASE_MS = 40_000;
/** More than any real connection gathers; a friend can't flood this tab with half-finished negotiations. */
const MAX_EARLY_CANDIDATES = 64;

interface Peer {
    userId: string;
    tab: string;
    pc: RTCPeerConnection;
    audio: HTMLAudioElement;
    /** Whether this side made the first offer, so only it restarts a failed connection. */
    offerer: boolean;
    restarted: boolean;
    startedAt: number;
    muted: boolean;
    level: Level | null;
    /** Signals waiting to go out, delivered one request at a time so the friend gets them in order. */
    outbox: Signal[];
    sending: boolean;
    /** Candidates that arrived before the offer or answer they belong to. */
    early: RTCIceCandidateInit[];
    work: Promise<void>;
    closed: boolean;
}

interface Level {
    analyser: AnalyserNode;
    samples: Float32Array<ArrayBuffer>;
}

/** A WebRTC mesh between friends in one room. Audio goes straight between browsers; the server only introduces them. */
export class VoiceCall {
    private state: VoiceState = VOICE_OFF;
    private tab = '';
    private stream: MediaStream | null = null;
    private iceServers: RTCIceServer[] = [];
    private peers = new Map<string, Peer>();
    private context: AudioContext | null = null;
    private ownLevel: Level | null = null;
    private timers: number[] = [];
    private generation = 0;
    private lastBeat = 0;

    constructor(
        private readonly code: string,
        private readonly you: string,
        private readonly onChange: (state: VoiceState) => void,
        /** The friends the server still counts as in voice, refreshed with every heartbeat. */
        private readonly onRoster: (userIds: string[]) => void,
    ) {}

    async join(): Promise<void> {
        if (this.state.status !== 'off') return;
        if (!navigator.mediaDevices?.getUserMedia || !window.RTCPeerConnection || !window.isSecureContext) {
            return this.update({ message: 'Voice needs a browser with microphone support, over HTTPS.' });
        }

        const generation = ++this.generation;
        this.update({ status: 'joining', message: 'Allow the microphone to join…' });
        // Created inside the tap, so mobile browsers let it run...
        this.context = new AudioContext();
        void this.context.resume().catch(() => undefined);

        try {
            const stream = await navigator.mediaDevices.getUserMedia({
                audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
                video: false,
            });
            if (generation !== this.generation) return stopTracks(stream);
            this.stream = stream;
            stream.getAudioTracks().forEach((track) => {
                track.onended = () => this.leave('Your microphone disconnected. Join again to retry.');
            });
            this.ownLevel = this.measure(stream);

            this.tab = crypto.randomUUID();
            const response = await send(`/rooms/${this.code}/voice`, 'POST', { peer: this.tab }).catch(() => null);
            if (generation !== this.generation) return;
            if (!response?.ok) throw new VoiceUnavailable();
            const { iceServers, peers } = (await response.json()) as {
                iceServers: RTCIceServer[];
                peers: { userId: string; peer: string }[];
            };

            this.iceServers = iceServers;
            this.lastBeat = Date.now();
            this.update({
                status: 'on',
                hasRelay: iceServers.some((server) => [server.urls].flat().some((url) => /^turns?:/i.test(url))),
            });
            this.timers.push(
                window.setInterval(() => void this.heartbeat(), HEARTBEAT_MS),
                window.setInterval(() => this.listenForSpeech(), SPEAKING_POLL_MS),
            );
            peers.forEach(({ userId, peer }) => this.call(userId, peer));
            this.describe();
        } catch (error) {
            if (generation !== this.generation) return;
            this.leave(failure(error));
        }
    }

    leave(message = '', { tell = true } = {}): void {
        ++this.generation;
        if (tell && this.tab && this.state.status !== 'off') {
            void send(`/rooms/${this.code}/voice`, 'DELETE', { peer: this.tab }, { keepalive: true }).catch(
                () => undefined,
            );
        }

        this.timers.forEach((timer) => clearInterval(timer));
        this.timers = [];
        [...this.peers.keys()].forEach((userId) => this.hangUp(userId));
        if (this.stream) stopTracks(this.stream);
        this.stream = null;
        this.ownLevel = null;
        void this.context?.close().catch(() => undefined);
        this.context = null;
        this.tab = '';
        this.state = { ...VOICE_OFF, message };
        this.onChange(this.state);
    }

    toggleMute(): void {
        const muted = !this.state.muted;
        this.stream?.getAudioTracks().forEach((track) => {
            track.enabled = !muted;
        });
        this.peers.forEach((peer) => this.post(peer, { type: 'mute', muted }));
        this.update({ muted, speaking: false });
    }

    playAudio(): void {
        this.update({ audioBlocked: false });
        void this.context?.resume();
        this.peers.forEach((peer) => this.play(peer.audio));
    }

    /** A signal from a friend's tab, relayed through the user's private channel. */
    receive(event: SignalEvent): void {
        if (event.room !== this.code || event.to !== this.tab || this.state.status !== 'on') return;
        if (!isSignal(event.signal)) return;

        let peer = this.peers.get(event.userId);
        if (peer && peer.tab !== event.from) {
            if (event.signal.type !== 'offer') return;
            // The friend rejoined from a fresh tab...
            this.hangUp(event.userId);
            peer = undefined;
        }
        if (!peer) {
            if (event.signal.type !== 'offer') return;
            peer = this.connect(event.userId, event.from, false);
        }

        const signal = event.signal;
        const target = peer;
        this.queue(target, () => this.handle(target, signal));
    }

    /** Someone in the room joined or left voice; only friends ever call this tab. */
    roomChanged(userId: string, inVoice: boolean): void {
        if (!inVoice && this.peers.has(userId)) {
            this.hangUp(userId);
            this.describe();
        }
    }

    /** A friend's browser lost the room, which is all we hear when it goes offline or crashes. */
    disappeared(userId: string): void {
        const peer = this.peers.get(userId);
        // A brief network blip drops the room channel but not a working call...
        if (!peer || peer.pc.connectionState === 'connected') return;
        this.hangUp(userId);
        this.describe();
    }

    /** The two of you stopped being friends, so the call ends right away. */
    cutOff(userId: string): void {
        if (!this.peers.has(userId)) return;
        this.hangUp(userId);
        this.describe();
    }

    /** Another tab of this user joined voice, which ends it here. */
    replaced(room: string, tab: string): void {
        if (room === this.code && tab === this.tab) this.leave('Voice moved to your other tab.', { tell: false });
    }

    private call(userId: string, tab: string): void {
        const peer = this.connect(userId, tab, true);
        this.queue(peer, async () => {
            await peer.pc.setLocalDescription(await peer.pc.createOffer());
            this.post(peer, { type: 'offer', sdp: peer.pc.localDescription!.sdp });
        });
    }

    private connect(userId: string, tab: string, offerer: boolean): Peer {
        const pc = new RTCPeerConnection({ iceServers: this.iceServers });
        const audio = document.createElement('audio');
        audio.autoplay = true;
        audio.setAttribute('playsinline', '');
        audio.dataset.voicePeer = userId;
        document.body.append(audio);

        const peer: Peer = {
            userId,
            tab,
            pc,
            audio,
            offerer,
            restarted: false,
            startedAt: Date.now(),
            muted: false,
            level: null,
            outbox: [],
            sending: false,
            early: [],
            work: Promise.resolve(),
            closed: false,
        };
        this.peers.set(userId, peer);

        this.stream?.getTracks().forEach((track) => pc.addTrack(track, this.stream!));
        pc.onicecandidate = ({ candidate }) => {
            if (candidate) this.post(peer, { type: 'candidates', candidates: [candidate.toJSON()] });
        };
        pc.ontrack = ({ streams, track }) => {
            const stream = streams[0] ?? new MediaStream([track]);
            audio.srcObject = stream;
            this.play(audio);
            peer.level = this.measure(stream);
        };
        pc.onconnectionstatechange = () => this.connectionChanged(peer);
        pc.oniceconnectionstatechange = () => this.connectionChanged(peer);
        this.describe();

        return peer;
    }

    private async handle(peer: Peer, signal: Signal): Promise<void> {
        const pc = peer.pc;
        switch (signal.type) {
            case 'mute':
                peer.muted = signal.muted;
                return this.describe();
            case 'candidates':
                if (!pc.remoteDescription) {
                    peer.early.push(...signal.candidates.slice(0, MAX_EARLY_CANDIDATES - peer.early.length));
                    return;
                }
                for (const candidate of signal.candidates) await pc.addIceCandidate(candidate);
                return;
            case 'offer':
                // Both joined at once and called each other: the lower id gives way...
                if (pc.signalingState !== 'stable' && Number(this.you) > Number(peer.userId)) return;
                peer.offerer = pc.signalingState === 'stable' ? peer.offerer : false;
                await pc.setRemoteDescription(description(signal));
                await this.addEarlyCandidates(peer);
                await pc.setLocalDescription(await pc.createAnswer());
                this.post(peer, { type: 'answer', sdp: pc.localDescription!.sdp });
                if (this.state.muted) this.post(peer, { type: 'mute', muted: true });
                return;
            case 'answer':
                if (pc.signalingState !== 'have-local-offer') return;
                await pc.setRemoteDescription(description(signal));
                await this.addEarlyCandidates(peer);
                if (this.state.muted) this.post(peer, { type: 'mute', muted: true });
                return;
        }
    }

    private async addEarlyCandidates(peer: Peer): Promise<void> {
        for (const candidate of peer.early.splice(0)) await peer.pc.addIceCandidate(candidate);
    }

    private connectionChanged(peer: Peer): void {
        if (peer.closed) return;
        const { connectionState, iceConnectionState } = peer.pc;
        const failed = connectionState === 'failed' || iceConnectionState === 'failed';

        if (failed && peer.offerer && !peer.restarted) {
            peer.restarted = true;
            this.queue(peer, async () => {
                if (peer.pc.signalingState !== 'stable') return;
                await peer.pc.setLocalDescription(await peer.pc.createOffer({ iceRestart: true }));
                this.post(peer, { type: 'offer', sdp: peer.pc.localDescription!.sdp });
            });
        }
        this.describe();
    }

    /** Runs one negotiation step at a time per friend, since WebRTC rejects overlapping ones. */
    private queue(peer: Peer, step: () => Promise<void>): void {
        peer.work = peer.work
            .then(() => (peer.closed ? undefined : step()))
            .catch((error: unknown) => {
                if (peer.closed) return;
                // Never log SDP or candidates: they hold network addresses and relay credentials...
                console.warn('[voice]', error instanceof Error ? error.name : 'Error', peer.pc.signalingState);
            });
    }

    private post(peer: Peer, signal: Signal): void {
        if (peer.closed) return;
        const last = peer.outbox.at(-1);
        if (
            signal.type === 'candidates' &&
            last?.type === 'candidates' &&
            last.candidates.length < MAX_CANDIDATES_PER_SIGNAL
        ) {
            last.candidates.push(...signal.candidates);
        } else {
            peer.outbox.push(signal);
        }
        void this.flush(peer);
    }

    private async flush(peer: Peer): Promise<void> {
        if (peer.sending) return;
        peer.sending = true;
        try {
            while (!peer.closed && peer.outbox.length) {
                const signal = peer.outbox.shift()!;
                const response = await send(`/rooms/${this.code}/signals`, 'POST', {
                    from: this.tab,
                    user_id: Number(peer.userId),
                    to: peer.tab,
                    signal,
                }).catch(() => null);

                if (response?.status === 409) return this.leave('You left voice. Join again to keep talking.');
                if (response?.status === 410) {
                    this.hangUp(peer.userId);
                    return this.describe();
                }
            }
        } finally {
            peer.sending = false;
        }
    }

    private async heartbeat(): Promise<void> {
        const response = await send(`/rooms/${this.code}/voice`, 'PUT', { peer: this.tab }).catch(() => null);
        if (response?.status === 409) return this.leave('Voice moved to your other tab.', { tell: false });
        if (response && [401, 403, 404, 419].includes(response.status)) {
            return this.leave('Voice chat ended. Join again to keep talking.', { tell: false });
        }
        if (!response?.ok) {
            // Offline too long: the server already dropped this tab, so stop sending audio nobody vouches for.
            if (Date.now() - this.lastBeat > LEASE_MS)
                this.leave('You lost connection to voice. Join again to keep talking.');
            return;
        }
        this.lastBeat = Date.now();

        const { peers } = (await response.json()) as { peers: { userId: string; peer: string }[] };
        this.onRoster(peers.map((peer) => peer.userId));
        // The server only lists friends still in voice, so anyone missing left, vanished, or is no longer a friend.
        this.peers.forEach((peer) => {
            const listed = peers.some((other) => other.userId === peer.userId && other.peer === peer.tab);
            const settling = Date.now() - peer.startedAt < STALE_AFTER_MS;
            if (!listed && !settling) this.hangUp(peer.userId);
        });
        this.describe();
    }

    private hangUp(userId: string): void {
        const peer = this.peers.get(userId);
        if (!peer) return;
        peer.closed = true;
        peer.pc.onicecandidate = null;
        peer.pc.ontrack = null;
        peer.pc.onconnectionstatechange = null;
        peer.pc.oniceconnectionstatechange = null;
        peer.pc.close();
        peer.audio.srcObject = null;
        peer.audio.remove();
        this.peers.delete(userId);
    }

    private play(audio: HTMLAudioElement): void {
        audio.play().catch(() => {
            if (audio.isConnected) this.update({ audioBlocked: true });
        });
    }

    private measure(stream: MediaStream): Level | null {
        if (!this.context) return null;
        try {
            const analyser = this.context.createAnalyser();
            analyser.fftSize = 512;
            this.context.createMediaStreamSource(stream).connect(analyser);
            return { analyser, samples: new Float32Array(analyser.fftSize) };
        } catch {
            return null;
        }
    }

    private listenForSpeech(): void {
        let changed = false;
        const speaking = !this.state.muted && isLoud(this.ownLevel);
        if (speaking !== this.state.speaking) changed = true;

        const peers = this.peerStates((peer) => !peer.muted && isLoud(peer.level));
        if (Object.entries(peers).some(([id, peer]) => this.state.peers[id]?.speaking !== peer.speaking)) {
            changed = true;
        }
        if (changed) this.update({ speaking, peers });
    }

    private describe(): void {
        const peers = this.peerStates((peer) => this.state.peers[peer.userId]?.speaking ?? false);
        const all = Object.values(peers);
        const connected = all.filter((peer) => peer.state === 'connected').length;
        const failed = all.some((peer) => peer.state === 'failed');

        let message = '';
        if (this.state.status === 'on') {
            if (!all.length) message = 'You’re in voice. Friends who join will hear you.';
            else if (failed)
                message = this.state.hasRelay
                    ? 'Couldn’t reach someone. Their network may block calls.'
                    : 'Couldn’t reach someone. Their network may block direct calls; try another network or turn off a VPN.';
            else if (connected < all.length) message = 'Connecting…';
        }
        this.update({ peers, message });
    }

    private peerStates(speaking: (peer: Peer) => boolean): Record<string, VoicePeer> {
        const states: Record<string, VoicePeer> = {};
        this.peers.forEach((peer) => {
            const { connectionState, iceConnectionState } = peer.pc;
            states[peer.userId] = {
                state:
                    connectionState === 'connected'
                        ? 'connected'
                        : connectionState === 'failed' || iceConnectionState === 'failed'
                          ? 'failed'
                          : 'connecting',
                muted: peer.muted,
                speaking: speaking(peer),
            };
        });
        return states;
    }

    private update(changes: Partial<VoiceState>): void {
        this.state = { ...this.state, ...changes };
        this.onChange(this.state);
    }
}

class VoiceUnavailable extends Error {}

function failure(error: unknown): string {
    if (error instanceof VoiceUnavailable) return 'Voice is unavailable right now. Try again.';
    switch (error instanceof DOMException ? error.name : '') {
        case 'NotAllowedError':
            return 'Microphone blocked. Allow it in your browser settings, then try again.';
        case 'NotFoundError':
            return 'No microphone found.';
        case 'NotReadableError':
            return 'Your microphone is busy in another app. Close it, then try again.';
        default:
            return 'Your microphone couldn’t start. Check it, then try again.';
    }
}

/** The server trims every string it receives, but an SDP must end with a line break... */
function description({ type, sdp }: { type: 'offer' | 'answer'; sdp: string }): RTCSessionDescriptionInit {
    return { type, sdp: sdp.endsWith('\r\n') ? sdp : `${sdp}\r\n` };
}

function isLoud(level: Level | null): boolean {
    if (!level) return false;
    level.analyser.getFloatTimeDomainData(level.samples);
    let sum = 0;
    for (const sample of level.samples) sum += sample * sample;
    return Math.sqrt(sum / level.samples.length) > SPEAKING_LEVEL;
}

function stopTracks(stream: MediaStream): void {
    stream.getTracks().forEach((track) => {
        track.onended = null;
        track.stop();
    });
}

/** Relayed signals come from another browser, so their shape is checked rather than trusted. */
function isSignal(signal: unknown): signal is Signal {
    if (typeof signal !== 'object' || signal === null) return false;
    const value = signal as Record<string, unknown>;
    switch (value.type) {
        case 'offer':
        case 'answer':
            return typeof value.sdp === 'string';
        case 'candidates':
            return (
                Array.isArray(value.candidates) &&
                value.candidates.length <= MAX_CANDIDATES_PER_SIGNAL &&
                value.candidates.every((candidate) => typeof candidate === 'object' && candidate !== null)
            );
        case 'mute':
            return typeof value.muted === 'boolean';
        default:
            return false;
    }
}
