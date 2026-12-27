<img src="web/icon-192.png" width="68" height="68" alt="Gold crown">

# President

[Play in your browser](https://drampelt.github.io/president/) · [Build and deployment](https://github.com/drampelt/president/actions/workflows/pages.yml)

Play President at a private table for two to eight. One person can play offline against up to seven bots. Friends can mix native desktop, desktop browser and mobile browser clients in the same round.

## Start on desktop

Install Nix with flakes enabled. On macOS, install the Command Line Tools for the system SDK. On Linux, use an X11 or XWayland session with a working GPU driver. The flake supplies Rust, the WebAssembly target, Clang, wasm-bindgen, Python and the Linux runtime libraries.

```sh
nix develop
cargo run --locked --release
```

For quicker iteration use `cargo run --locked`. The first build compiles Bevy and iroh. The art, fonts and sounds are embedded, so the native executable can run outside the project folder.

On macOS run `./build-macos.sh` in the dev shell for a locally signed `target/release/President.app`. It is built for the current architecture and has no distribution certificate or notarization.

## Web and phones

GitHub Actions runs the offline tests and builds the web app in parallel on pushes and pull requests to `main`. When both jobs pass on `main`, Pages publishes the contents of `dist/`. The public relay test is opt-in for local development.

From the dev shell, build the static site and serve a local copy.

```sh
./build-web.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist
```

Open [localhost](http://127.0.0.1:8080/) in a WebGL 2 browser. For other devices, put the contents of `dist/` on an HTTPS static host. Serve WASM as `application/wasm` and enable Brotli or gzip for the initial download. Deploy the whole folder together and allow revalidation of `sw.js`. No game server is needed.

Mobile uses the same Bevy game as an installable web app. Open the HTTPS URL on a phone and choose **Add to Home Screen** or **Install app**. Portrait gives more room for touch controls. Once the service worker has cached the game, solo tables work offline. Online play always needs connectivity. This project does not produce App Store or Play Store binaries.

Online launches fetch the latest page. The JavaScript and WebAssembly share a versioned URL suffix so browsers can reuse them until the game changes. The service worker replaces the offline copy only after the new download succeeds. If an update arrives while you're playing, the game waits until you return to the main menu before reloading. Installed apps also check when brought back to the foreground.

## Set up a table

1. Pick **Play solo** or **Host table**. Use **+** and **−** to adjust the total seat count, including yourself. The default is four. Tap your name to change it and tap a bot's level to cycle through Easy, Medium and Hard.
2. Open **House rules** to set the variants before dealing. In a private table, use **Copy invite** and share it privately. A browser host copies a link. A desktop host copies an invite code. Guests can open a link or use **Join table** and **Paste invite** with either format.
3. Wait for your friends to appear. Each one replaces a bot. Press **Deal cards** when ready. Remaining seats play as bots. A disconnected guest's seat passes to a Medium bot. A new table is needed to rejoin once play begins.
4. Tap cards to select a single, matching ranks or a same-suit run. You can select the cards in any order. **Hint** selects a legal move. **Play** or Enter submits the selection. **Pass** sits out until the pile clears. Each play lands on the existing stack until it clears. Open **Menu** to review the rules, toggle sound or leave.
5. The first player out becomes President. The last becomes Scum and leads the next round. The host can deal again from the results screen.
6. If tribute is enabled, tap any two cards as President or one as Vice President. **Hint** picks the lowest cards. **Reset** clears the selection. Press **Give cards** to confirm. Green dots briefly mark cards you received.

You start with a random name like **Sunny Otter**. Tap it in the lobby or before joining to choose your own name (up to 12 letters, numbers and spaces). The web app remembers your choice in this browser when local storage is available. Random names last for the current session.

Starting in round two, the round header shows your title and each opponent’s nameplate shows their title beside their card count. Narrow seats use **Pres.**, **VP** and **V. Scum**. A numbered title marks a place earned in the current round. A red last-place **Scum** label marks a fallen President. Previous titles disappear once someone claims that place.

**Sound** on the home screen or table menu mutes all audio on your device. In **Menu**, **Voice** switches spoken updates on or off independently. Both settings last until you close the game. Desktop, web and mobile use the same 15 embedded English recordings for special plays and finishes. They work offline without a device speech engine. Combined announcements play one at a time. Turning off **Voice** stops the current line and clears the queue while effects continue.

8 clear, revolution, Jack back, 3♠ reversal and Downfall each have a distinct sound. Combined events play in order. The President gets a gold burst, a crown and a shower of coins. Each later player who empties their hand gets a shorter chime and burst. The remaining player is ranked automatically. Effects are embedded and were edited from original foley generated with Sound.

## Rules at this table

Lead a single, a set of equal ranks or a run. Match the type and number of cards, then beat the rank or the starting rank of the run. Suits have equal strength. The usual order from weakest to strongest is 3 through Ace, then 2, then the optional Joker. Once all other eligible players pass, the last successful player leads again. If that player went out, the next active seat leads.

| Option | Effect |
| --- | --- |
| Runs | On by default. Play at least three consecutive ranks in one suit. For example, 4♥ 5♥ 6♥ beats 3♠ 4♠ 5♠. A five-card run needs a five-card reply. Reversed order requires a lower start. K–A–2 is valid, A–2–3 is not, and Jokers cannot join a run. |
| Revolution | Four of a kind reverses the ordinary ranks until another revolution or a new round. |
| 8 clear | Any play containing an 8 clears the pile, including a run. |
| Joker | Adds one high single that stays high during reversals. |
| 3♠ reversal | The lone three of spades can beat the Joker and clear the pile. Requires Joker. |
| Jack back | Any play containing a Jack toggles the order for the current pile. It combines with revolution. |
| Tribute | On subsequent deals the President chooses any two cards in exchange for Scum’s two strongest. With at least four players, the Vice President chooses one for Vice Scum’s strongest. Middle ranks are Citizens. Bots give their weakest cards. |
| Downfall | Off by default. From round two, if someone else goes out first, the defending President immediately becomes Scum. Their cards are discarded privately. The other players continue for the remaining places. When only one place remains it is assigned automatically. Downfall works with or without tribute. |
| 3♦ opening | The first lead must include the three of diamonds. With this off, the host leads the first round. |

## Multiplayer design

Use the same build on every device. The eight-seat release uses protocol version 2. The host shuffles, validates each move and runs bots. The host sends each guest only their own hand, the public state and other players' card counts. Every command is tied to its connection, round and turn. A modified host can see the full deal, so play with people you trust. Anyone with the invite can take an available seat before the deal.

The transport uses [iroh](https://docs.rs/iroh/1.7.0/iroh/) with the default public [relay map](https://docs.rs/iroh/1.7.0/iroh/endpoint/enum.RelayMode.html). Invites carry the host's temporary endpoint ID and relay. Native peers can upgrade to a direct path. Browser connections use relays. Public relays can throttle traffic or become unavailable. Keep the host running and in the foreground, especially on a phone. Closing the host ends the table. There is no account service, matchmaking, host migration or saved state.

## Announcer recordings

The game embeds 15 mono, 24 kHz WAV files from `assets/voice/`. The optional voice shell renders them locally with [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) and [ONNX Runtime](https://github.com/thewh1teagle/kokoro-onnx). Normal builds and players use the finished recordings directly.

To change the lines, pacing or voice blend, edit `tools/render-voice.py` and run the following from the project root.

```sh
nix develop .#voice --command uv run --script tools/render-voice.py
```

The first run downloads the model and voice bank (about 354 MB total) and Python dependencies. Nix checks both model files against the hashes in `flake.nix`. The script mixes the Michael and Fenrir voice styles, replaces the WAVs and writes a sample to `target/voice/preview.wav`. Listen to the sample, then rebuild the game to embed the new audio.

## Development checks

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo test --locked relay_table -- --ignored
./build-web.sh
```

The regular tests include two rounds for every combination of the eight switches at each table size. The opt-in integration test contacts public relays with direct paths disabled. It joins seven guests, compares private hands, plays a turn and disconnects a guest to verify bot takeover.

The table, card atlas and icons are generated by `cargo run --example art`. The bundled DM Serif Display font is distributed under the [SIL Open Font License](assets/OFL.txt).
