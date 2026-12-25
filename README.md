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
3. A member sends a **proof**: a photo, an amount and the day. They can add a photo from before the work too.
   People who worked together share one proof: whoever sent it passes on a link, and the others add their own names.
4. A *different* organiser reviews it. GreenProof points out photos that match or resemble another one in the group, and
   photos whose stored date doesn't fit. The organiser can correct the amount, approve, or reject with a reason.
5. Approving writes an entry to the **public record**.

For the day itself, a drive has a printable poster: scanning its QR code signs people up and opens the form for that
drive. Members can print a summary of everything they had approved, and organisers a report of a drive, with or without the
list of who did how much. **Run it again** copies a drive for the next time.

No signal at the site? The website opens without a connection once someone has signed in on that phone, and proof waits
there until it can be sent.

### What "verified" means

An organiser looked at the photo and approved it, and nothing has changed since. GreenProof can't know whether a photo
is honest; it makes sure someone is answerable for saying so, and that the claim can't be quietly edited later.

Every entry in the record holds a SHA-256 hash of its contents and of the entry before it. A proof's page recalculates
the whole chain in the visitor's browser and compares the amount, date, name and photo with it. The record has no names
in it, only salted hashes, so deleting your name from a proof really does remove it.

A hash chain alone doesn't stop whoever runs the server from rebuilding all of it. The timestamp on Sui does, for every
entry before it.

## Run it for real

You need a server with [Docker](https://docs.docker.com/engine/install/), ports 80 and 443 open, and a domain name that
points to it. Then put your domain in a file called `.env`:

```sh
DOMAIN=green.example.org
```

and start it:

```sh
docker compose up -d --build
```

[Caddy](https://caddyserver.com) gets the https certificate and renews it. Open your domain and create the first account.

These are optional, in the same `.env` file:

| Setting | What it does |
| --- | --- |
| `SIGNUPS=invited` | New people need a group's invite link, and only organisers can start more groups. Good for a single club |
| `SMTP_URL`, `MAIL_FROM` | Lets people reset a forgotten password by email, and hear when their proof is checked if they turn that on. See `.env.example` |

### Looking after it

Put `docker compose exec greenproof` in front of these.

| Command | What it does |
| --- | --- |
| `greenproof backup /data/backup` | Copies the database and photos while the site runs. Then `docker compose cp greenproof:/data/backup .` brings the copy out. To restore, use that folder as `DATA_DIR` |
| `greenproof reset-link EMAIL` | Makes a one-day password link to pass on yourself |
| `greenproof test-mail EMAIL` | Checks the mail settings |
| `greenproof remove-photo CODE` | Takes down one proof's photo and name |
| `greenproof remove-group SLUG` | Deletes a group with everything in it |
| `greenproof check [FILE]` | Checks the record, or a downloaded copy of it |
| `greenproof anchor` | Timestamps the record on Sui |

To update, run `git pull` and `docker compose up -d --build`. The database upgrades itself; make a backup first.

### Free for students, on Azure

[Azure for Students](https://azure.microsoft.com/free/students) needs no bank card. It gives full-time university
students (18 or older) $100 of credit a year. The server size below has free hours for the first 12 months. The credit
covers what isn't free, such as the public address. If the credit runs out, Azure switches the site off.

GitHub builds GreenProof after each change to `main`, so this small server only has to download it.

1. In the [Azure portal](https://portal.azure.com), search for **Policy**, open **Assignments**, then **Allowed resource
   deployment regions**. Student accounts can only use the regions listed there. Pick the nearest.
2. Create a **virtual machine** in that region: Ubuntu Server 24.04 LTS (x64), size **B2ats v2**, no infrastructure
   redundancy, a 64 GiB Premium SSD, inbound ports **80** and **443**, and auto-shutdown off.
3. On its overview page, click **Not configured** beside **DNS name**, and choose a name. This is your free domain, such as
   `my-club.southeastasia.cloudapp.azure.com`.
4. Under **Operations**, open **Run command**, then **RunShellScript**. Run this with your own domain at the end:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/Ling2609/greenproof/main/deploy/setup.sh | bash -s -- my-club.southeastasia.cloudapp.azure.com
   ```

5. Open your domain and create the first account straight away. After that, people need a group's invite link to join.

To update, run the same command again. It makes a backup on the server first, but that is lost if the server is, so copy
one somewhere else now and then. The same command works on any Ubuntu server. Its settings are in `/opt/greenproof/.env`.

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
