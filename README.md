# GreenProof

Clubs and communities plant trees, clean rivers and collect used cooking oil. GreenProof turns that work into
something they can show: members send a photo and an amount, an organiser checks it, and each approved proof gets a
page (and a printable certificate with a QR code) that anyone can verify.

![A proof's page, with its photo, amount, QR code and the checks that passed](docs/proof.png)

## Try it

You need [Node.js 22+](https://nodejs.org) and [Rust](https://rustup.rs).

```sh
npm ci
npm run build
cargo run --manifest-path server/Cargo.toml demo   # adds sample data
cargo run --manifest-path server/Cargo.toml        # http://localhost:3001
```

Sign in as `organiser@example.com` or `member@example.com` with the password `greenproof-demo`. The sample people are
made up, and the sample photos are drawings that say so. For a real site, skip `demo` and create an account instead.

To work on the code, run `npm run dev` and open http://localhost:5173. The site reloads as you edit; restart the
command after changing the server.

## How it works

1. Someone starts a **group** and shares its invite link.
2. An organiser starts a **drive**: one thing to count (trees, kg of litter), with dates, a goal, and what the photo should show.
3. A member sends a **proof**: a photo, an amount and the day.
4. A *different* organiser reviews it. GreenProof points out photos that match or resemble another one in the group, and
   photos whose stored date doesn't fit. The organiser can correct the amount, approve, or reject with a reason.
5. Approving writes an entry to the **public record**.

### What "verified" means

An organiser looked at the photo and approved it, and nothing has changed since. GreenProof can't know whether a photo
is honest; it makes sure someone is answerable for saying so, and that the claim can't be quietly edited later.

Every entry in the record holds a SHA-256 hash of its contents and of the entry before it. A proof's page recalculates
the whole chain in the visitor's browser and compares the amount, date, name and photo with it. The record has no names
in it, only salted hashes, so deleting your name from a proof really does remove it.

A hash chain alone doesn't stop whoever runs the server from rebuilding all of it. The timestamp on Sui does, for every
entry before it.

## Run it for real

```sh
PUBLIC_URL=https://green.example.org TRUST_PROXY=1 docker compose up -d --build
```

Put a proxy that handles https in front, such as [Caddy](https://caddyserver.com):

```
green.example.org {
    reverse_proxy localhost:3001
}
```

https is required, because browsers only allow the in-page checks there. Set `TRUST_PROXY=1` only when there is a proxy,
and don't leave port 3001 open to the internet beside it.

| Command | What it does |
| --- | --- |
| `greenproof` | Starts the website |
| `greenproof reset-link EMAIL` | Makes a one-day link for someone who forgot their password. The site sends no email |
| `greenproof check [FILE]` | Checks the record, or a downloaded copy of it |
| `greenproof backup FILE` | Copies the database while the site is running. Copy the `photos` folder too |
| `greenproof anchor` | Timestamps the record on Sui |

With Docker, put `docker compose exec greenproof` in front. Settings are listed by `greenproof help`.

## Timestamp the record on Sui

This is optional, and only the person running the site needs a wallet. It uses the
[`sui` command line tool](https://docs.sui.io/guides/developer/getting-started/sui-install), with an address that has
some SUI for fees.

```sh
cd sui-contract/greenproof_sui
sui client publish                       # note the package ID
sui client call --package PACKAGE_ID --module record --function create_and_keep --args "Your site's name"
                                         # note the Record and RecordCap object IDs
```

Then, once a day or as often as you like:

```sh
SUI_NETWORK=testnet SUI_PACKAGE=0x… SUI_RECORD=0x… SUI_CAP=0x… greenproof anchor
```

The Docker image doesn't include `sui`, so run this from a build on the host, with `DATA_DIR` pointing at the same data.
Keep the `RecordCap`: without it, no more timestamps can be added to that record.

## Tests

```sh
cargo test --manifest-path server/Cargo.toml   # server
cd sui-contract/greenproof_sui && sui move test --build-env testnet
npx playwright install chromium                # once
npm run build && cargo build --manifest-path server/Cargo.toml && npm test
```

The browser tests go through the whole journey, tamper with the record to see that it is caught, and check every page
for accessibility problems and for fitting screens from 320 to 1280 pixels wide.

## Where things are

| Folder | |
| --- | --- |
| `src/` | The website: React, TypeScript, Tailwind |
| `server/` | The server: Rust, axum, SQLite. The built website is packed inside it |
| `sui-contract/` | The Move contract that holds timestamps |
| `tests/` | Browser tests |
