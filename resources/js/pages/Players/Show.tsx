import { router } from '@inertiajs/react';
import { useState } from 'react';

import Layout from '../../components/Layout';
import { formatMode } from '../../lib/cards';

interface Props {
    player: { id: string; name: string; memberSince: string };
    isYou: boolean;
    stats: { games: number; wins: number; bestScore: number | null; averagePlacement: number | null };
    recentGames: {
        id: number;
        playedAt: string;
        mode: string;
        targetScore: number;
        finalScore: number;
        placement: number;
        won: boolean;
        players: number;
    }[];
    friendship: { id: number; status: 'friends' | 'incoming' | 'outgoing' } | null;
    blockId: number | null;
}

const options = { preserveScroll: true };

export default function Show({ player, isYou, stats, recentGames, friendship, blockId }: Props) {
    const [copied, setCopied] = useState(false);
    const winRate = stats.games > 0 ? Math.round((stats.wins / stats.games) * 100) : 0;
    const since = new Date(player.memberSince).toLocaleDateString(undefined, { month: 'long', year: 'numeric' });

    const share = async () => {
        const url = window.location.href;
        if (navigator.share) {
            await navigator.share({ title: `${player.name} on Open7`, url }).catch(() => undefined);
            return;
        }
        await navigator.clipboard.writeText(url);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    };

    return (
        <Layout title={player.name}>
            <section className="panel page-panel" style={{ maxWidth: 760 }}>
                <h2>{player.name}</h2>
                <p className="muted">Playing since {since}</p>

                <div className="row">
                    {isYou ? (
                        <button type="button" onClick={() => void share()}>
                            {copied ? 'Link copied!' : 'Share your profile so friends can add you'}
                        </button>
                    ) : blockId ? (
                        <>
                            <span className="muted">You blocked {player.name}.</span>
                            <button type="button" onClick={() => router.delete(`/blocks/${blockId}`, options)}>
                                Unblock
                            </button>
                        </>
                    ) : (
                        <>
                            <FriendButton player={player} friendship={friendship} />
                            <button
                                type="button"
                                onClick={() =>
                                    confirm(`Block ${player.name}? This also removes them from your friends.`) &&
                                    router.post('/blocks', { user_id: player.id }, options)
                                }
                            >
                                Block
                            </button>
                        </>
                    )}
                </div>

                <div className="stat-grid">
                    <div>
                        <strong>{stats.games}</strong>
                        <small>games</small>
                    </div>
                    <div>
                        <strong>{stats.wins}</strong>
                        <small>wins</small>
                    </div>
                    <div>
                        <strong>{winRate}%</strong>
                        <small>win rate</small>
                    </div>
                    <div>
                        <strong>{stats.bestScore ?? '–'}</strong>
                        <small>best score</small>
                    </div>
                    <div>
                        <strong>{stats.averagePlacement ? stats.averagePlacement.toFixed(1) : '–'}</strong>
                        <small>average place</small>
                    </div>
                </div>

                <h3>Recent games</h3>
                {recentGames.length > 0 ? (
                    <table className="history-table">
                        <thead>
                            <tr>
                                <th>Date</th>
                                <th>Place</th>
                                <th>Score</th>
                                <th className="hide-narrow">Mode</th>
                            </tr>
                        </thead>
                        <tbody>
                            {recentGames.map((game) => (
                                <tr key={game.id} className={game.won ? 'won' : ''}>
                                    <td>{new Date(game.playedAt).toLocaleDateString()}</td>
                                    <td>
                                        {game.won ? '🏆 ' : ''}
                                        {game.placement} of {game.players}
                                    </td>
                                    <td>{game.finalScore}</td>
                                    <td className="hide-narrow">
                                        {formatMode(game.mode)} to {game.targetScore}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                ) : (
                    <div className="account-empty">No finished games yet.</div>
                )}
            </section>
        </Layout>
    );
}

function FriendButton({ player, friendship }: Pick<Props, 'player' | 'friendship'>) {
    if (!friendship) {
        return (
            <button
                className="primary"
                type="button"
                onClick={() => router.post('/friends', { user_id: player.id }, options)}
            >
                Add friend
            </button>
        );
    }

    if (friendship.status === 'incoming') {
        return (
            <button
                className="primary"
                type="button"
                onClick={() => router.put(`/friends/${friendship.id}`, {}, options)}
            >
                Accept friend request
            </button>
        );
    }

    const label = friendship.status === 'friends' ? 'Remove friend' : 'Cancel friend request';
    return (
        <>
            <span className="muted">{friendship.status === 'friends' ? '✓ Friends' : 'Request sent'}</span>
            <button
                type="button"
                onClick={() =>
                    (friendship.status !== 'friends' || confirm(`Remove ${player.name} from your friends?`)) &&
                    router.delete(`/friends/${friendship.id}`, options)
                }
            >
                {label}
            </button>
        </>
    );
}
