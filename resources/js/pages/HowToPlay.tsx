import { Link, usePage } from '@inertiajs/react';

import CardView from '../components/CardView';
import Layout from '../components/Layout';
import type { Category, SharedProps } from '../types';

function category(ruleId: string): Category {
    if (/_(PLUS|MINUS)_\d+$|_X2$|_DIV2$/.test(ruleId)) return 'MODIFIER';
    if (/_\d+$|_ZERO$|_UNLUCKY_7$|_LUCKY_13$/.test(ruleId)) return 'NUMBER';
    return 'ACTION';
}

function Cards({ rules, note }: { rules: string[]; note?: string }) {
    return (
        <figure className="rule-cards">
            <div>
                {rules.map((ruleId, index) => (
                    <CardView
                        key={index}
                        small
                        card={{
                            id: index,
                            ruleId,
                            category: category(ruleId),
                            sourceDeck: ruleId.startsWith('VENGEANCE') ? 'VENGEANCE' : 'CLASSIC',
                        }}
                    />
                ))}
            </div>
            {note && <figcaption>{note}</figcaption>}
        </figure>
    );
}

function Rule({ rules, name, children }: { rules: string[]; name: string; children: React.ReactNode }) {
    return (
        <div className="rule-card">
            <Cards rules={rules} />
            <p>
                <strong>{name}.</strong> {children}
            </p>
        </div>
    );
}

export default function HowToPlay() {
    const { auth } = usePage<SharedProps>().props;

    return (
        <Layout title="How to play">
            <article className="panel page-panel legal how-to-play">
                <h2>How to play</h2>
                <p className="muted">
                    Push your luck: draw cards for points, and stop before you draw a number you already have.
                </p>

                <nav className="rule-jump" aria-label="Sections">
                    <a href="#basics">Basics</a>
                    <a href="#scoring">Scoring</a>
                    <a href="#classic">Classic</a>
                    <a href="#vengeance">Vengeance</a>
                    <a href="#mixed">Mixed</a>
                    <a href="#options">Table options</a>
                </nav>

                <h3 id="basics">The goal</h3>
                <p>
                    A game is played over several rounds, and points from each round add up. When a round ends with
                    someone at or past the target score (200 unless the table changed it), the player with the most
                    points wins. If two players tie for the lead, you play another round.
                </p>

                <h3>Your turn: Hit or Stay</h3>
                <p>Each round starts with everyone getting one card. Then, on your turn, choose one:</p>
                <ul>
                    <li>
                        <strong>Hit</strong> to draw a card and add it to your row.
                    </li>
                    <li>
                        <strong>Stay</strong> to stop drawing for the rest of the round and keep the points in your row.
                    </li>
                </ul>
                <p>
                    The round ends when nobody is left drawing, and anyone at the table can then start the next one. If
                    your turn timer runs out, you stay automatically.
                </p>

                <h3>Busting</h3>
                <Cards rules={['CLASSIC_4', 'CLASSIC_9', 'CLASSIC_11', 'CLASSIC_9']} note="A second 9: bust." />
                <p>
                    Draw a number you already have and you <strong>bust</strong>: you’re out of the round and score
                    nothing for it. Only numbers can bust you. The more numbers in your row, the riskier each draw gets.
                </p>

                <h3>Open 7</h3>
                <Cards
                    rules={[
                        'CLASSIC_0',
                        'CLASSIC_2',
                        'CLASSIC_3',
                        'CLASSIC_5',
                        'CLASSIC_8',
                        'CLASSIC_10',
                        'CLASSIC_12',
                    ]}
                    note="Seven different numbers."
                />
                <p>
                    Get seven numbers in your row without busting and you hit <strong>Open 7</strong>. The round ends at
                    once for everyone, and you score a <strong>+15</strong> bonus on top of your cards.
                </p>

                <h3 id="scoring">Scoring a round</h3>
                <Cards
                    rules={['CLASSIC_3', 'CLASSIC_8', 'CLASSIC_12', 'CLASSIC_X2', 'CLASSIC_PLUS_4']}
                    note="(3 + 8 + 12) × 2 + 4 = 50"
                />
                <ol>
                    <li>Add up your numbers.</li>
                    <li>
                        A <strong>×2</strong> doubles that total, then a <strong>÷2</strong> halves it (rounded down).
                    </li>
                    <li>
                        Add your <strong>+</strong> and <strong>−</strong> modifiers.
                    </li>
                    <li>Add the Open 7 bonus if you got it.</li>
                </ol>
                <p>
                    Modifiers only count if you have at least one number. A round score can’t go below 0 unless the
                    table allows negative scores. Players who bust score 0.
                </p>

                <h3 id="classic">Classic deck</h3>
                <p>
                    Numbers 0 to 12. Each number has as many copies as its value, so there are twelve 12s but a single
                    1, plus one 0. Modifiers (+2 to +10 and ×2) go straight into your row and never bust you. The action
                    cards are:
                </p>
                <Rule rules={['CLASSIC_FREEZE']} name="Freeze">
                    Pick a player still drawing, yourself included. They stop right away and keep what they have.
                </Rule>
                <Rule rules={['CLASSIC_FLIP_THREE']} name="Flip Three">
                    Pick a player still drawing, yourself included. They must draw three cards, one at a time, stopping
                    early if they bust or the round ends. A Second Chance they draw works right away. Other action cards
                    are played after the three.
                </Rule>
                <Rule rules={['CLASSIC_SECOND_CHANCE']} name="Second Chance">
                    Keep it in your row. The next time you’d bust, the duplicate and the Second Chance are thrown away
                    instead and you keep playing. You can hold only one, so if you draw another, give it to a player
                    still drawing who doesn’t have one. If nobody can take it, it’s thrown away.
                </Rule>

                <h3 id="vengeance">Vengeance deck</h3>
                <p>
                    A meaner deck where you hurt other players. Numbers go from 0 to 13, and the modifiers are negative:
                    −2 to −10 and ÷2. When you draw a modifier, you <strong>give it to any player</strong> who hasn’t
                    busted, even one who has stayed. Staying doesn’t make you safe here: the action cards below can
                    still make you draw or take cards from your row. The special numbers:
                </p>
                <Rule rules={['VENGEANCE_ZERO']} name="The Zero">
                    While it’s in your row you can’t choose to stay, and your round scores 0 unless you reach Open 7. If
                    your timer runs out, you draw instead.
                </Rule>
                <Rule rules={['VENGEANCE_UNLUCKY_7']} name="Unlucky 7">
                    Throws away every number and modifier in your row, then stays as your 7. It never busts you, but
                    another 7 will.
                </Rule>
                <Rule rules={['VENGEANCE_LUCKY_13']} name="Lucky 13">
                    Can sit next to an ordinary 13 without busting you, and both count toward Open 7.
                </Rule>
                <p>The action cards:</p>
                <Rule rules={['VENGEANCE_JUST_ONE_MORE']} name="Just One More">
                    Pick a player still in the round, even one who stayed. They draw one card, then they’re made to
                    stay.
                </Rule>
                <Rule rules={['VENGEANCE_FLIP_FOUR']} name="Flip Four">
                    Pick a player still in the round, even one who stayed. They must draw four cards, one at a time,
                    stopping early if they bust or the round ends.
                </Rule>
                <Rule rules={['VENGEANCE_STEAL']} name="Steal">
                    Take any card from another player’s row and put it in yours. Steal, Swap and Discard work on the
                    rows of players still drawing or who have stayed.
                </Rule>
                <Rule rules={['VENGEANCE_SWAP']} name="Swap">
                    Pick two cards in two different players’ rows and swap them.
                </Rule>
                <Rule rules={['VENGEANCE_DISCARD']} name="Discard">
                    Throw away any one card from any player’s row.
                </Rule>
                <p>
                    A number that arrives by Steal or Swap counts as if you drew it: a duplicate busts you, and a
                    seventh number is an Open 7.
                </p>

                <h3 id="mixed">Mixed</h3>
                <p>Both decks shuffled together, with every card above in play. What’s different from Vengeance:</p>
                <ul>
                    <li>Negative modifiers and ÷2 go into your own row, like any other modifier.</li>
                    <li>Numbers clash across decks: a Classic 8 and a Vengeance 8 bust you.</li>
                    <li>Just One More, Flip Four and Steal must target another player, never yourself.</li>
                </ul>

                <h3 id="options">Table options</h3>
                <p>The host picks these in the lobby before the game starts.</p>
                <ul>
                    <li>
                        <strong>Straight Mode</strong> (Classic): holding five or more consecutive numbers, like
                        4-5-6-7-8 in any order, scores +10 if you don’t bust.
                    </li>
                    <li>
                        <strong>Allow negative scores</strong> (Mixed): round scores can drop below 0.
                    </li>
                    <li>
                        <strong>Open 7 penalty</strong> (Mixed): instead of taking +15, whoever hits Open 7 can give −15
                        to any opponent, even one who busted. This can push them below 0 even when negative scores are
                        off.
                    </li>
                    <li>
                        <strong>Brutal Mode</strong> (Vengeance): scores can go negative, the Open 7 penalty applies,
                        and players who have busted can still be given modifiers, which count against their 0.
                    </li>
                    <li>
                        <strong>Target score</strong>: how many points win the game.
                    </li>
                </ul>

                <p>
                    Open7 is open source. Found a bug or have an idea?{' '}
                    <a href="https://github.com/johnstef99/open7/issues" target="_blank" rel="noopener noreferrer">
                        Open an issue on GitHub
                    </a>
                    .
                </p>

                {auth.user ? (
                    <p className="rule-start">
                        <Link className="primary" as="button" href="/">
                            Find a game
                        </Link>
                    </p>
                ) : (
                    <p className="rule-start">
                        <Link href="/register">Create an account</Link> to play, or <Link href="/login">log in</Link>.
                    </p>
                )}
            </article>
        </Layout>
    );
}
