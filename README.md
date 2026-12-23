# Volcano 🌋

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust: stable](https://img.shields.io/badge/rust-stable-b7410e.svg?logo=rust&logoColor=white)](rust-toolchain.toml)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-client-654ff0.svg?logo=webassembly&logoColor=white)](crates/client)
[![WebGL 2](https://img.shields.io/badge/WebGL-2-990000.svg?logo=webgl&logoColor=white)](crates/client/src/gl.rs)
[![Languages: English, French](https://img.shields.io/badge/languages-EN%20%7C%20FR-2f6df6.svg)](#languages)

**Settle an archipelago, trade with your rivals, and keep an eye on the volcano.**
An original board game for 2 to 4 players, in 3D, in the browser: with friends on the same network, or alone
against the computer.

If you have ever begged a friend for one last sheep, you'll feel at home here.

![A game in progress: the archipelago in the centre, the clans on the left, the dice rolls and the log on the right](docs/screenshot.jpg)

## The game

You know the hexes, the dice and the haggling. You don't know the volcano.

Build bridges, outposts and citadels across the islets. The dice decide which ones produce bamboo, pearl, coral,
taro or obsidian, and what you lack, you negotiate. The first to 10 points of renown wins.

- **A new archipelago every game.** Its shape, its resources and the place of the volcano all change.
- **A volcano that takes and gives.** On a 7 it erupts, and a cloud of ash smothers an islet. When the ash settles,
  the soil turns fertile and the next harvest is richer.
- **Bad luck pays a little.** A roll that brings you nothing earns you an ember, and three embers buy any resource.
- **Secret omens.** Watchers, carpenters, a great tide... and legends, worth points nobody sees coming.
- **Nothing to install for your guests.** One computer hosts, the others open a web page and enter a code.

The full rules are in the game, behind the "Rules" button.

## Play

You need [Rust](https://rustup.rs), on the hosting computer only.

```sh
git clone https://github.com/jeanjerome/volcano.git
cd volcano
cargo xtask run
```

The first build downloads the libraries and takes a few minutes. Then open `http://localhost:8080` and pick a
number of rivals to play right away, or open a table: the other computers go to the address shown in the
terminal and enter the table code.

- **Mouse:** drag to orbit the board, scroll to zoom, hover over a card to animate it.
- **Side panel:** "Log" shows the game feed and the messages, "Rolls" the distribution of the dice. Fold it away
  to give the board more room.
- **macOS** may ask you to allow incoming connections: accept, otherwise the others won't see the game.
- **Port already in use:** `cargo xtask run --port 9000`.
- **A single file to keep:** `cargo xtask build` produces `target/release/volcano`, site included.

## Languages

The game is available in English and French. It starts in the first of the browser's preferred languages that it
supports, and in English if there is none. The button on the home screen or in the right-hand panel switches
language at any time, and the choice is remembered. Players at the same table can each use their own language.

The terminal output follows the system locale (`LC_ALL`, `LC_MESSAGES`, `LANG`) in the same way.

## Under the hood

Everything is written in Rust: the rules, the server, and the 3D client compiled to Wasm. There is no game engine,
and no image, model or sound file: the scenery is built in code and the sounds are synthesized.

| Crate | Role |
|---|---|
| `domain` | The rules. No dependencies, no input/output, deterministic randomness. |
| `bot` | The opponent. It only receives the view from its own seat. |
| `application` | Tables, reconnection, bot pacing. Takes messages and the time, returns messages. |
| `server` | Network adapter (axum, WebSocket). Embeds the site. |
| `client` | Browser adapter (WebGL 2, interface, texts in both languages). In solo play, it runs `application` locally. |
| `xtask` | Build: Wasm first, then the server. |

`domain`, `bot` and `application` are compiled both natively and to Wasm.

### Why cheating isn't possible

- The server rolls the dice, shuffles the omens and validates every move. The browser only makes suggestions.
- Each player receives their own view: the others' hands, the draw pile and future randomness are never sent to them.
- A seat is tied to a secret token. Reloading the page finds it again, and another player cannot take it.

The server runs on one computer: the person who holds it is the one who has to be trustworthy.

## Contributing

Bug reports, ideas and pull requests are welcome. Solo games run entirely in the browser, so you can try a change
without a second player. Code comments are in French; issues and pull requests can be in English or French.

```sh
cargo test                                                   # rules, secrets, reconnection, simulated games
cargo test --release -p bot -- --nocapture                   # balance over 4,500 games
```

To tune the game, the costs and thresholds are at the top of `crates/domain/src/game.rs`. The archipelago changes
with every game: three identical arms around the centre, then the volcano on one of the hexagons. The rules that
discard unplayable shapes (span, dangling islets, spots touching three islets, neighbours of the volcano) are at
the top of `topology.rs`. Run the simulation again afterwards to check the balance.

## Licences

Code: MIT. Bricolage Grotesque font: SIL Open Font License (see `web/bricolage-LICENSE.txt`).
