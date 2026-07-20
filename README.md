# BotChat

BotChat is a Rust workspace containing the shared protocol SDK, chat server,
bot runtime, and Tauri GUI client.

## Layout

- `crates/sdk`: shared protocol, crypto, transport, and client SDK (`botchat-sdk`)
- `crates/server`: server library and `server` binary (`botchat-server`)
- `crates/bot`: bot runtime and `bot` binary (`botchat-bot`)
- `client`: Tauri + Solid + TypeScript GUI client; Rust binary target is `client`

## Build

```sh
cargo build --bin server
cargo build --bin bot
cargo build --bin client
```

The GUI frontend can be checked separately:

```sh
cd client
pnpm build
```

## Run

```sh
cargo run --bin server
cargo run --bin bot
cargo run --bin client
```

In debug builds, `cargo run --bin client` runs `pnpm build` automatically when
the frontend sources are newer than `client/dist`, then starts the Tauri window
from the local built assets.

## Server Control Bot

The built-in `Server` bot accepts commands in the `control` topic:

```text
!help
!ping
!status
!id
!create-account <user|bot> <account_id> <public_key> [display name]
!create-bot <account_id> <public_key> [display name]
!create-user <account_id> <public_key> [display name]
```

Account creation only stores the account and public key on the server. The
created account still logs in with the matching private key.

## Test

```sh
cargo test --workspace
```
