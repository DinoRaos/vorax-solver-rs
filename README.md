# Vorax Solver (Rust)

[![Downloads](https://img.shields.io/github/downloads/DinoRaos/vorax-solver-rs/total)](https://github.com/DinoRaos/vorax-solver-rs/releases)

> **Unofficial fan project.** Not affiliated with or endorsed by XD Inc., the developer and publisher of
> Torchlight: Infinite. Game names and images belong to their owners. Use at your own risk.

A small Windows overlay for **Surgical Preparation**, the Vorax minigame of Torchlight: Infinite (SS11). It
follows your game, reads the board when it changes and marks the move the Solver advises: the card (or the
reroll) to take, the tanks to target, and how often that line reaches 840k.

![The overlay during a Vorax round: a cyan outline on the Anesthetic Tincture - Agito card, tank 2's glass glowing cyan, and the pill "Anesthetic Tincture - Agito → tank 2 · 33% reach 840k" at the top](docs/overlay.jpg)

Inspired by CoffeeBns's Tartarus Simulator and tidewarden's Vorax Solver (see [Credits](#credits)). Under the
overlay is a game engine, Solver and screen reader in Rust, and a Solver that plays 1,024 imagined games to the
end for every option (see [How far the Solver looks ahead](#how-far-the-solver-looks-ahead)).

**Read-only.** It reads the game window and the game's log file and draws on top. It never clicks or presses
keys, and it doesn't inject into or change the game: you make every move (see [AGENTS.md](AGENTS.md)). Changes
that add input automation won't be accepted.

## What it shows

- an outline on the card to take, or on the reroll button (cyan by default; five colours in the tray menu);
- a glowing outline on the glass of each tank to target;
- one small pill at the top with the move and how often it reaches 840k;
- a dashed outline and a short warning on a card it couldn't read, as the advice has to leave that card out (a
  switch in the tray menu turns these off).

Nothing else is drawn, and nothing is drawn outside the Surgical Preparation screen. The marks only show while the
game is in front.

## Requirements

- **Windows 10 or 11.** The game borderless or windowed, not exclusive fullscreen.
- **The game's log turned on.** In the game: Esc → **Account Related** → **Enable Log**, then log out and back
  in. The overlay finds `UE_game.log` through Steam (or start it with `--log <path>`). The log only says *when*
  the board changes; everything else is read from the picture.

**Any game language.** With the game in English, card names are read with Windows' English text recognition, and
the icons cover what it misses. In any other language, or without it, cards go by their icons, colours and family
symbols, with nothing to install. Tested on real games in Simplified and Traditional Chinese, German and Russian
(see [How well it reads](#how-well-it-reads)); the game's other languages should work the same way but haven't been
played.

**The overlay's own language.** English, German, Russian, Simplified and Traditional Chinese, one click apart in the
tray menu. The translations are made by AI, so expect some mistakes. Cards go by the game's own names where a
recorded game, a player's list or Moebing's simulator showed them, by a machine's otherwise.

## Download

Get `vorax-overlay.exe` from the [latest release](https://github.com/DinoRaos/vorax-solver-rs/releases/latest) and run
it; there is nothing to install. Windows may say "Windows protected your PC" because the program isn't signed:
click **More info** → **Run anyway**. The release notes list each file's SHA-256 if you want to check your
download.

**Updates.** At start the overlay asks this project's GitHub releases once whether a newer version is out; nothing
about you or your games is sent. When there is one, the tray menu offers it with what's new, and **Update now**
downloads it, checks it against the SHA-256 GitHub gives for it, and restarts into it. It advises with the data
it was built with (see **Data** below); a new release brings any change.

## Build from source

You need [Rust](https://rustup.rs) (stable) and the Visual Studio Build Tools with "Desktop development with C++".

```powershell
git clone https://github.com/DinoRaos/vorax-solver-rs.git
cd vorax-solver-rs
cargo build --release                          # a few minutes the first time
.\target\release\vorax-overlay.exe
```

## Use

Start a Vorax game and the marks appear when the cards settle. Other ways to start it:

```powershell
.\target\release\vorax-overlay.exe --shelley 4   # your Intern Shelley level (default 6; remembered)
.\target\release\vorax-overlay.exe --selftest    # checks the log, the game window, a capture and the text reader
.\target\release\vorax-overlay.exe --demo        # a sample board's marks over the game for 15 s (switch to the game)
.\target\release\vorax-overlay.exe --preview shot.png out.png   # the marks drawn onto a saved screenshot
.\target\release\vorax-overlay.exe --frames D:\frames   # also saves every picture it reads (for reporting a misread)
```

| Key | |
|---|---|
| Ctrl+Alt+V | show or hide the overlay |
| Ctrl+Alt+X | read the board now |
| Ctrl+Alt+Q | quit |

<img src="docs/menu.png" alt="The tray menu: version, game log status, Show overlay, Read the board now, Intern Shelley level 1-6, marker colour, language, warnings about unread cards, Your runs, Quit" width="252" align="right">

The tray icon's menu has the same, plus your **Intern Shelley level** (1–6, remembered), the marks' colour, the
overlay's language, a switch for the warnings about unread cards, the version, and **Your runs**: every run the
overlay read, newest first, with its instruments and how the odds of reaching 840k went, opened board by board with
a click (the advised move, the instruments, the tanks). **Raw log** there opens the debug log itself
(`%APPDATA%\VoraxRs\overlay.log`), for [reporting a misread](#reporting-a-misread).

When a card is still flying as the board is read, the overlay looks again a moment later (up to three times),
and hides its marks rather than leave ones for a board that's gone.

<br clear="right">

**Your runs**, closed in English and opened in German, Simplified Chinese and Russian:

<img src="docs/runs.png" alt="Your runs in English with every run closed: when it was played, its last round and score, how the odds went, its instruments, and the last odds of reaching 840k" width="49%"> <img src="docs/runs-de.png" alt="Your runs in German with the newest run opened: each board's round, the advised move, the odds, and the tanks or instruments" width="49%">
<img src="docs/runs-zh.png" alt="The same run in Simplified Chinese" width="49%"> <img src="docs/runs-ru.png" alt="The same run in Russian" width="49%">

**Intern Shelley level.** It sets the instrument rerolls the advice counts on while they aren't on screen: a
potion board doesn't show them, so the overlay carries the count last read on an instrument offer, and before any
offer this game, the level's.

**Data.** The card odds (as of Oct 22, 2026), the board value and the screen reader's references are built in
(`data/`). The offers match real games, but their start didn't, so that comes from recorded games read with the
fixed reader (Nov 4, 2026: three tanks in most games, about one in ten with four, and far fewer Bosses:
`data/realOdds.json`). A few real games start with six tanks, which that start leaves out.

**Rare ULT cards the Solver can't play out** are simply advised whenever they're offered: a Xenopanacea, a Holy
Water rite, and the five-card Dissection chain, whose cards print only flavour text (one recorded game that took
them all ended past 18M).

## How it works

1. **Log** (`crates/vorax-scan/src/live.rs`): follows `UE_game.log` every 250 ms; its lines say when a new board
   has settled.
2. **Picture**: Windows Graphics Capture of the game window only, started for that board and stopped after,
   frames grabbed until two in a row look alike; cut to the game's client area; no mouse, and on Windows 11 no
   yellow border.
3. **Reading** (`crates/vorax-scan`): tanks, cards, round, rerolls, instruments and the instrument tracker. Cards
   by their titles through Windows' OCR where those read as English names, else by their icons' edges, colours and
   family symbols. In real games about 0.2 s per board in English (nine in ten under 0.6 s), and about 1 s in other
   languages, where the text reader is tried first.
4. **Advice** (`crates/vorax`): the Solver's look-ahead on every core. In real games (12 threads, the game running
   beside it) half the boards took about 0.1 s or less, nine in ten under 0.25 s, the slowest 0.36 s.
5. **Overlay** (`crates/vorax-overlay`): a transparent, click-through, topmost window over the game's picture,
   shown only while the game is in front, redrawn only when the advice changes.

## How far the Solver looks ahead

For every option (each card on its best tanks, the next best plays, a reroll) the Solver plays imagined games to
the end: random next hands from the card odds, random outcomes, later choices judged by the board value (see
below). It counts how many reach 840k (the "% reach 840k" in the pill) and advises the option that did best. Each
imagined game is one "future"; the more of them, the less a close call between two options comes down to luck in
the Solver's own futures. The same 3,000 simulated games, started as the card odds of Oct 22 say (see below),
played with the Solver's full advice:

| Board value | Futures per option | Reached 840k (Oct 22 start) | Hardest recorded board, 12 threads |
|---|---|---|---|
| Linear | 64 | 69.3% | 0.01 s |
| Trees | 64 | 71.8% | 0.06 s |
| Linear | 256 | 78.9% | 0.05 s |
| Trees | 256 (v0.2.0) | 79.2% | 0.28 s |
| Trees | 512 | 81.0% | 0.55 s |
| **Linear (built in)** | **1,024** | **81.5%** | **0.20 s** |

From 64 to 1,024 futures, 12 more games in a hundred reach 840k (a split that uneven by luck is less than a 0.1%
chance); against v0.2.0, 2.3 more (1.4%), with the advice ready sooner. On fewer cores the time grows in
proportion (8 threads: about 0.3 s on the hardest board), most boards being several times faster.

Those games, and every simulated comparison further down, start as the card odds of Oct 22 said they would, with
more tanks and Bosses than real games have. They show how the settings compare. With the start measured on recorded
games (fewer tanks, far fewer Bosses) the built-in Solver reaches 840k in **65.7%** of 3,000 games: that's the
figure to expect, and the "% reach 840k" in the pill counts on that start. A board value trained on those odds did no better (66.4% against 67.2% over 1,380 games
on the same seeds), so the one built in stays.

Recorded real games look about the same: of 64 played to the end, 37 (58%) showed 840k or more, and 6 more ended too
close to the line to tell from their pictures, so somewhere from 58% to 67%. They span several versions of the overlay,
misreads included, and the advice wasn't always followed, so this is a rough check, not a measure of the Solver. A low
first number isn't the end either: 12 of the 21 games that opened below 40% got there.

## How well it reads

Real games at 1080p, every card compared by eye with the picture it was read from, as they were first read:

| Game's language | Games | Potions | Instruments |
|---|---|---|---|
| English | 14 | 544 of 544 | 156 of 156 |
| Simplified Chinese | 3 | 115 of 115 | 33 of 33 |
| Traditional Chinese | 3 | 125 of 125 | 36 of 36 |
| Russian | 3 | 113 of 116 | 39 of 39 |
| German | 3 | 122 of 127 | 39 of 39 |

Of the English games, 4 were played on this version. The other 10 are older recordings, picked evenly, that it read
again and was partly tuned on. In the other languages the third game of each was played on this version, with no card
wrong. The misses were all in the first two Russian and German games and are fixed. With the fixes, 570 of 571 cards
read right on the first two games of each other language and three earlier ones, the last one caught in the middle of
its animation. English games went through the same changes with no hand read differently, over 987 recorded boards.

The same boards with their pictures changed on the computer (187 from the first two games of each other language and
the earlier ones, 83 English):

| Picture | Cards, other languages | Tank numbers, other languages | Cards, English | Cards, English without OCR | Tank numbers, English |
|---|---|---|---|---|---|
| As captured | 99.8% | 100% | 100% | 99.6% | 100% |
| Brighter (gamma 0.6) | 99.5% | 99.5% | 99.6% | 97.2% | 98.8% |
| Brighter (× 1.3) | 99.8% | 99.7% | 100% | 99.6% | 99.6% |
| Darker (gamma 1.6) | 98.4% | 99.5% | 100% | 98.8% | 98.8% |
| Darker (× 0.8) | 99.3% | 98.3% | 100% | 99.2% | 97.6% |
| Darker (× 0.7) | 99.8% | 99.5% | 100% | 98.8% | 99.0% |
| Low contrast | 99.8% | 99.5% | 100% | 98.4% | 98.8% |
| Shrunk to 720p | 99.8% | 95.4% | 99.2% | 99.6% | 95.0% |
| Shrunk to 900p | 99.8% | 99.1% | 100% | 99.2% | 98.8% |
| Enlarged to 1440p | 99.8% | 99.9% | 100% | 99.6% | 99.8% |
| Enlarged to 4K | 99.8% | 100% | 100% | 99.6% | 99.8% |

Read that with some care:

- **Only 1080p is real.** The other sizes are pictures rescaled from it, and a game drawn at 1440p or 4K looks
  sharper than that. Real ones, other window shapes and the game's UI scale haven't been played.
- **About a dozen games in other languages is few**, and some of the tuning was done on these very games.
- **The game's other languages** haven't been played at all.
- **At 720p the tanks' numbers are the weak spot**, about one in twenty off.

### Reporting a misread

Start the overlay with `--frames <a folder>`, play until a board reads wrong, and drag that board's pictures into a
[new issue](https://github.com/DinoRaos/vorax-solver-rs/issues/new): 3 to 5 PNGs are plenty, no zip. Their names
start with the time they were taken.

Those pictures hold the game's window and nothing else on your screen. The Surgical Preparation screen shows no
character name, but look through them first: whatever the game draws over it, such as a message from a friend, is in
the picture. Anything attached to an issue is public, and may stay reachable by its link even after you delete it.

The **Raw log** helps too. From v0.3.0 it leaves your home folder out of any path, but lines from older versions can
hold your Windows user name, so search it for your name before attaching it.

## Why Rust

An overlay that sits next to the game all evening asks for:

- **Speed.** The Solver's look-ahead plays out many futures for every option, and every future rates thousands of
  boards; on all cores even the hardest board's advice in a real game was ready in about a third of a second. The
  game state is a fixed-size value that copies in a single memcpy, and [rayon](https://github.com/rayon-rs/rayon)
  spreads the futures over every core.
- **Reading in a fraction of a second.**
- **One small program.** A ~6 MB exe with no runtime, browser or Electron, idle while the board doesn't change.
  It uses what Windows already has: Windows Graphics Capture for the game window alone, Windows OCR for card
  titles, and a layered window for the marks.
- **Training at scale.** The same engine plays thousands of simulated games a second, so the board value learns
  from millions of them.

## The board value

Inside the futures, the Solver judges where a board is headed by its board value: the final score (counted up to
840k) that games from a board like it tend to reach, given its monsters, instruments and round. The one built in
is linear, 656 weights per round, fitted on simulated games.

We also trained 120 decision trees (gradient boosting, fitted with [LightGBM](https://github.com/microsoft/LightGBM))
on 30 million boards from 1.5 million simulated games. With 64 futures per option they did better: 72.1% of 6,000
games reached 840k against 68.9% (luck: less than 0.1%), and v0.1.6 to v0.2.0 shipped them. With more futures the
Solver leans on the board value less, and at 256 the two are even (79.2% and 78.9% of 3,000 games, luck: 80%),
while the trees take five times as long to evaluate. So the time goes into futures: the linear board value at
1,024 futures beats the trees at 256 and matches them at 512 (table above).

```powershell
.\target\release\vorax train --games 2000000 --out linear.json    # a linear board value, fitted here
.\target\release\vorax train --games 1500000 --rows boards.bin    # boards as rows, for fitting trees
.\target\release\vorax sim --policy solver --futures 1024 --games 3000 --model a.json --scores a.txt
.\target\release\vorax gate built-in.txt a.txt                    # seed by seed: more games reaching 840k?
.\target\release\vorax sim --policy solver --futures 1024 --model b.json --against a.txt   # stops once it's clear
```

`--against` is a sequential test (as chess engines test their changes): the challenger plays the champion's games a
batch at a time and stops as soon as it's clearly better or not (5% error each way), so a clear result takes a
fraction of the games. One idea it ruled out: spending the futures by successive halving (dropping the worse half
of the options round by round) reached 840k in 80.1% of 1,440 games against 81.6% for every option alike.

## The `vorax` command

```powershell
.\target\release\vorax advise screen.json      # the Solver's advice for a screen (ScreenState JSON)
.\target\release\vorax advise --quick < s.json # this round's expected score only
.\target\release\vorax read shot.png --advise  # read a screenshot of the game (and advise on it)
.\target\release\vorax sim --games 1000 --policy value   # value | steer | solver (--futures N, as the overlay: 1024)
.\target\release\vorax bench fixtures          # advice timings on the 8 recorded screens
.\target\release\vorax info                    # the data in use
```

`--model <model.json|none>` on any command plays with another board value.

## Tests

`cargo test --release --workspace` replays recorded traces, so a change can't make the engine, Solver or reader
play differently by accident:

- 300 random games (normal and sandbox starts, every instrument), 11,137 actions: the full state after every
  action, including the RNG state, board value and build progress;
- 60 boards: options, expected values (with rollouts, steering and the board value), choices, shortlists,
  potion and instrument futures, and the instrument picker;
- 8 screens: the Solver's full advice (64 futures per option) and its quick advice;
- 8 whole games played by the bots;
- the rare ULT cards: a rite, a Xenopanacea or a Dissection is always the advice, and The Holiest Water is played
  out like any card;
- the screen reader on 8 test frames, each as it is, shrunk to 3/4 and recoloured (the game window found in each,
  every field, score, problem and ranking, the card titles with three stand-in text readers, and the instrument
  tracker through a game), and the log settler on a recorded game log;
- pictures from real games of what once read wrong: tanks behind flares and candle flames, thin Chinese digits,
  Russian text running off a card, a hand of four, a picture scaled up to 4K, names' colours on 13 monsters, and no
  text reader at all;
- 8 instrument panels from real games, each on 6 screen sizes from 720p to 4K and ultrawide;
- the round and the instrument tracker's rules.

The engine and the Solver match exactly, floats included, and the reader's numbers to a billionth. The tests play
with the linear board value the traces were recorded with (`fixtures/boardValue-linear.json`, the one built in), and
also check that a board's features give exactly what it computes.

## Speed

Solver advice on the 8 recorded screens with 1,024 futures: up to 0.2 s a screen on 12 threads, up to about 1.4 s
on one core. Whole games: about 27,000 a second with the board-value bot; a game with the Solver's full advice at
every move (1,024 futures) takes about 3 s per game when 12 cores each play their own.

## Layout

| Path | What |
|---|---|
| `crates/vorax` | engine (`game.rs`, `context.rs`, `effects.rs`), board value (`value.rs`), bots (`bot.rs`), Solver (`advisor.rs`) |
| `crates/vorax-scan` | screen reader, instrument tracker and log settler (`scan.rs`, `titles.rs`, `track.rs`, `live.rs`) |
| `crates/vorax-overlay` | the overlay: `draw.rs` (the marks), `pipeline.rs`, and `app/` (capture, OCR, window, tray menu, your runs, updates) |
| `crates/vorax-cli` | the `vorax` command, and training (`train.rs`) |
| `data/` | cards, odds, the board value; `data/scan/` the reader's references |
| `fixtures/` | what the tests replay: recorded traces, the linear board value, test screenshots and a game log |

## Credits

Inspired by:

- **CoffeeBns's [Tartarus Simulator](https://github.com/blahdot3h/tartarus-simulator)**
  ([twitch.tv/coffeebns](https://twitch.tv/coffeebns)): following the game's log and reading the game window,
  the approach this overlay follows. No code from it is used here.
- **tidewarden's [Vorax Solver](https://github.com/tidewarden/tli-vorax-simulator)**: the game engine, Solver,
  screen reader and data here began as a Rust port of its last open version (7b4c9ba, Oct 22, 2026, MIT), itself
  based on [Moebing's Vorax simulator](https://github.com/Moebing/Torchlight-Infinite-SS11-Vorax-simulator)
  (MIT). Nothing from it after that version is used.

Traditional Chinese card names: from the list [lauhinsnsd-dotcom](https://github.com/lauhinsnsd-dotcom) offered in
[Issue #2](https://github.com/DinoRaos/vorax-solver-rs/issues/2), checked against a Traditional client and based in
part on Moebing's simulator. Simplified Chinese card names: from Moebing's simulator where it has them.

## License

[MIT](LICENSE): use, copy, change and share it freely, keeping the copyright and license notice. The notice keeps
tidewarden's and Moebing's copyright lines, as their MIT license requires for work built on theirs.
