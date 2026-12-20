<h1 align="center">OPEN<span>7</span></h1>

<p align="center">A real-time, push-your-luck card game to play with friends in the browser.</p>

<p align="center"><strong><a href="https://open7.party">Play at open7.party</a></strong></p>

---

Each turn you **hit** to flip a card or **stay** to bank your points. Flip a number you already have and you bust,
losing everything from the round. Collect seven different numbers and you **Open 7**: the round ends on the spot and
you score a bonus. Action cards freeze players, force them to draw, or save you from a bust. The first to the target
score wins.

## Features

- **Three decks.** Classic; Vengeance, with negative modifiers and cards that steal, swap and discard; and Mixed,
  which shuffles both together. Optional rules: Brutal targeting, a Straight bonus, negative scores and an Open 7
  penalty.
- **Real-time rooms** for up to six players, with live updates over WebSockets, turn timers, emoji reactions and a
  waitlist for the next game.
- **Bots** fill empty seats and take over for anyone who leaves mid-game, until that player comes back.
- **Quick match** pairs strangers in a public room that starts on its own.
- **Friends**, with requests, blocking, room invitations and push notifications.
- **Profiles and rankings**, with game history and weekly, monthly and all-time leaderboards.
- **Installable** as an app on phones and desktops, with an offline page and layouts for every screen size.

## Built with

- [Laravel for Rust](https://laravel.com/rust/docs): the backend, with Postgres, Redis, queues, scheduling and
  Reverb for WebSockets
- [Inertia](https://inertiajs.com), React and TypeScript for the frontend, built with Vite
- A rules engine with no I/O in [`src/game`](src/game), tested on its own in [`tests/game`](tests/game). The same
  code compiles to WebAssembly through [`wasm`](wasm), so games against bots and pass-and-play games at `/play` run in
  the browser and work offline

## Running it locally

You need Rust (stable) with the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`), Node
22.18 or newer, Docker, and the `laravel` CLI. Vite compiles the rules engine to WebAssembly whenever it starts or
`src/game` changes. Without the CLI, use `cargo run --`
in place of `laravel` in the commands below.

```sh
cp .env.example .env
laravel key:generate
docker compose up -d   # Postgres, Valkey (Redis) and Mailpit
npm install
laravel migrate
```

For live updates, set `BROADCAST_CONNECTION=reverb` in `.env` and fill in `REVERB_APP_ID`, `REVERB_APP_KEY` and
`REVERB_APP_SECRET` with any values you like.

Then run each of these in its own terminal:

```sh
laravel dev            # the app, queue worker and Vite, at http://localhost:8000
laravel reverb:start   # WebSockets
laravel schedule:work  # closes abandoned rooms and keeps bots moving
```

Emails, such as verification and password resets, are delivered to Mailpit at http://localhost:8025.

Push notifications are optional. To turn them on, set `VAPID_PUBLIC_KEY` and `VAPID_PRIVATE_KEY` to a Web Push key
pair. Any VAPID key generator works.

## Tests and checks

```sh
cargo test --workspace         # the rules engine and HTTP feature tests (needs Postgres and Valkey running)
cargo clippy --workspace --all-targets
cargo fmt
npm run types:check
npm run check
```

## Card art

The card art lives in [`resources/art/cards`](resources/art/cards) as SVGs and source PNGs.
[`render.sh`](resources/art/cards/render.sh) renders them into the sharp, pre-sized PNGs the game serves. After
changing art, bump `ART_VERSION` in `resources/js/lib/cards.ts` and `CARD_ART_VERSION` in `public/sw.js` so players
get the new images.

## Running your own copy

Set `APP_ENV=production`, `APP_DEBUG=false`, a real `APP_URL`, a mail provider, and `CONTACT_EMAIL`, which is the
address shown on the privacy policy and terms.

The [`Dockerfile`](Dockerfile) builds one image. With no arguments it serves the app; run it again with `migrate
--force` once per deploy, and keep `queue:work`, `schedule:work` and `reverb:start` running beside it. Restart them
all together when `APP_NAME` changes, because the cache and session names derive from it.

### Error reporting (optional)

Open7 can report errors, logs and traces to [Sentry](https://sentry.io). It stays off unless you configure it. Set
these at runtime, using your server project's DSN and its OTLP traces endpoint and public key from **Client Keys
(DSN)**:

```ini
SENTRY_DSN=
OTEL_EXPORTER_OTLP_TRACES_ENDPOINT=
OTEL_EXPORTER_OTLP_TRACES_HEADERS="x-sentry-auth=sentry sentry_key=<public-key>"
OTEL_TRACES_SAMPLER=parentbased_traceidratio
OTEL_TRACES_SAMPLER_ARG=0.1
```

For the browser, pass your frontend project's DSN as the `VITE_SENTRY_DSN` build argument. To make production stack
traces readable, also pass `SENTRY_ORG` and `SENTRY_PROJECT`, and a Sentry auth token as the `sentry_auth_token`
build secret. The build then uploads source maps and leaves them out of the image:

```shell
SENTRY_AUTH_TOKEN=... docker build \
    --build-arg VITE_SENTRY_DSN=... --build-arg SENTRY_ORG=... --build-arg SENTRY_PROJECT=... \
    --secret id=sentry_auth_token,env=SENTRY_AUTH_TOKEN .
```

## License

Open7 is open source under the [MIT license](LICENSE.md).

Open7 is an independent fan project inspired by push-your-luck card games such as Flip 7. It isn’t affiliated with
or endorsed by The Op Games.
