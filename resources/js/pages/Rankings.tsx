import { Link, usePage } from '@inertiajs/react';

import Layout from '../components/Layout';
import { formatMode } from '../lib/cards';
import type { SharedProps } from '../types';

type Period = 'week' | 'month' | 'all';

const PERIODS: [Period, string, string][] = [
    ['week', 'This week', 'Games in the last 7 days'],
    ['month', 'This month', 'Games in the last 30 days'],
    ['all', 'All time', 'Every game so far'],
];

interface Winner {
    id: number;
    name: string;
    wins: number;
    gamesPlayed: number;
}

interface HighScore {
    id: number;
    name: string;
    finalScore: number;
    targetScore: number;
    margin: number;
    mode: string;
}

const place = (index: number) => (index < 3 ? ['🥇', '🥈', '🥉'][index] : `#${index + 1}`);

interface Props {
    period: Period;
    winners: Winner[];
    highScores: HighScore[];
}

export default function Rankings({ period, winners, highScores }: Props) {
    const me = usePage<SharedProps>().props.auth.user?.id;
    const description = PERIODS.find(([value]) => value === period)?.[2];

    return (
        <Layout title="Rankings">
            <section className="panel page-panel" style={{ maxWidth: 1040 }}>
                <h2>Global rankings</h2>
                <p className="ranking-subtitle">
                    Only games with at least two people count, so wins against bots don’t.
                </p>
                <nav className="period-tabs" aria-label="Ranking period">
                    {PERIODS.map(([value, label]) => (
                        <Link
                            key={value}
                            href={value === 'all' ? '/rankings' : `/rankings?period=${value}`}
                            aria-current={value === period ? 'page' : undefined}
                            preserveScroll
                        >
                            {label}
                        </Link>
                    ))}
                </nav>
                <div className="ranking-grid">
                    <section className="ranking-board">
                        <div className="ranking-title">
                            <span>🏆</span>
                            <div>
                                <h3>Most wins</h3>
                                <small>{description}</small>
                            </div>
                        </div>
                        <div className="ranking-list">
                            {winners.map((row, index) => (
                                <div key={row.id} className={`ranking-row ${String(row.id) === me ? 'is-me' : ''}`}>
                                    <span className="ranking-place">{place(index)}</span>
                                    <span className="ranking-player">
                                        <Link className="player-link" href={`/players/${row.id}`}>
                                            {row.name}
                                        </Link>
                                        {String(row.id) === me && <small>You</small>}
                                    </span>
                                    <strong>
                                        {row.wins}
                                        <small>of {row.gamesPlayed} games</small>
                                    </strong>
                                </div>
                            ))}
                            {winners.length === 0 && <div className="account-empty">No wins in this period yet.</div>}
                        </div>
                    </section>
                    <section className="ranking-board">
                        <div className="ranking-title">
                            <span>⚡</span>
                            <div>
                                <h3>High scores</h3>
                                <small>Winning score above target</small>
                            </div>
                        </div>
                        <div className="ranking-list">
                            {highScores.map((row, index) => (
                                <div
                                    key={row.id}
                                    className={`ranking-row ranking-score ${String(row.id) === me ? 'is-me' : ''}`}
                                >
                                    <span className="ranking-place">{place(index)}</span>
                                    <span className="ranking-player">
                                        <span className="ranking-player-name">
                                            <Link className="player-link" href={`/players/${row.id}`}>
                                                {row.name}
                                            </Link>
                                            {String(row.id) === me && <small>You</small>}
                                        </span>
                                        <span className="ranking-game-config">
                                            <em>{formatMode(row.mode)}</em>
                                            <em>Target {row.targetScore}</em>
                                            <small>Won with {row.finalScore}</small>
                                        </span>
                                    </span>
                                    <strong>
                                        +{row.margin}
                                        <small>points</small>
                                    </strong>
                                </div>
                            ))}
                            {highScores.length === 0 && (
                                <div className="account-empty">No games in this period yet.</div>
                            )}
                        </div>
                    </section>
                </div>
            </section>
        </Layout>
    );
}
