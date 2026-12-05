import { Link, router } from '@inertiajs/react';

import Layout from '../components/Layout';
import type { Friend } from '../types';

interface Props {
    friends: Friend[];
    incoming: Friend[];
    outgoing: Friend[];
    recentPlayers: { id: string; name: string }[];
    blocked: { id: string; name: string; blockId: number }[];
}

const options = { preserveScroll: true };

export default function Friends({ friends, incoming, outgoing, recentPlayers, blocked }: Props) {
    const accept = (friend: Friend) => router.put(`/friends/${friend.friendshipId}`, {}, options);
    const remove = (friend: Friend) => router.delete(`/friends/${friend.friendshipId}`, options);
    const add = (id: string) => router.post('/friends', { user_id: id }, options);
    const block = (id: string, name: string) =>
        confirm(`Block ${name}? They won’t be able to send you friend requests.`) &&
        router.post('/blocks', { user_id: id }, options);

    return (
        <Layout title="Friends">
            <section className="panel page-panel">
                <h2>Friends</h2>
                <p className="muted">
                    Only friends can invite you to games, so you never get notifications from strangers. Add people from
                    their profile or from the players you’ve met at the table.
                </p>

                {incoming.length > 0 && (
                    <>
                        <h3>Friend requests</h3>
                        <div className="people-list">
                            {incoming.map((friend) => (
                                <div key={friend.friendshipId} className="person-row">
                                    <PlayerLink {...friend} />
                                    <div className="actions">
                                        <button className="primary" type="button" onClick={() => accept(friend)}>
                                            Accept
                                        </button>
                                        <button type="button" onClick={() => remove(friend)}>
                                            Decline
                                        </button>
                                        <button type="button" onClick={() => block(friend.id, friend.name)}>
                                            Block
                                        </button>
                                    </div>
                                </div>
                            ))}
                        </div>
                    </>
                )}

                <h3>Your friends</h3>
                <div className="people-list">
                    {friends.map((friend) => (
                        <div key={friend.friendshipId} className="person-row">
                            <PlayerLink {...friend} />
                            <div className="actions">
                                <button
                                    type="button"
                                    onClick={() =>
                                        confirm(`Remove ${friend.name} from your friends?`) && remove(friend)
                                    }
                                >
                                    Remove
                                </button>
                            </div>
                        </div>
                    ))}
                    {friends.length === 0 && <div className="account-empty">No friends yet.</div>}
                </div>

                {outgoing.length > 0 && (
                    <>
                        <h3>Waiting for an answer</h3>
                        <div className="people-list">
                            {outgoing.map((friend) => (
                                <div key={friend.friendshipId} className="person-row">
                                    <PlayerLink {...friend} />
                                    <div className="actions">
                                        <button type="button" onClick={() => remove(friend)}>
                                            Cancel
                                        </button>
                                    </div>
                                </div>
                            ))}
                        </div>
                    </>
                )}

                {recentPlayers.length > 0 && (
                    <>
                        <h3>People you’ve played with</h3>
                        <div className="people-list">
                            {recentPlayers.map((player) => (
                                <div key={player.id} className="person-row">
                                    <PlayerLink {...player} />
                                    <div className="actions">
                                        <button type="button" onClick={() => add(player.id)}>
                                            Add friend
                                        </button>
                                    </div>
                                </div>
                            ))}
                        </div>
                    </>
                )}

                {blocked.length > 0 && (
                    <>
                        <h3>Blocked</h3>
                        <div className="people-list">
                            {blocked.map((player) => (
                                <div key={player.blockId} className="person-row">
                                    <PlayerLink {...player} />
                                    <div className="actions">
                                        <button
                                            type="button"
                                            onClick={() => router.delete(`/blocks/${player.blockId}`, options)}
                                        >
                                            Unblock
                                        </button>
                                    </div>
                                </div>
                            ))}
                        </div>
                    </>
                )}
            </section>
        </Layout>
    );
}

function PlayerLink({ id, name }: { id: string; name: string }) {
    return (
        <Link className="player-link" href={`/players/${id}`}>
            {name}
        </Link>
    );
}
