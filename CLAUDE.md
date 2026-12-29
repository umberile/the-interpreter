# The Interpreter

A Windows desktop game about lying as the only interpreter in an interrogation, on an engine written for it in Rust. The full brief is `docs/BRIEF.md`; read it first. The simulation is explained in `docs/SIMULATION.md`. `docs/STORY.md` holds the true story and is full of spoilers.

## Rules that are easy to break

- **Spoilers.** The owner plays this. Keep solutions and later story turns out of messages to them.
- **Privacy.** The repository is public, history included. No secrets, no names, no email addresses. Run `git config core.hooksPath tools/hooks` in every new clone: the hook blocks them. The commit author must be `noreply@anthropic.com`.
- **No engines or frameworks**, and no ready-made rendering, interface, audio or dialogue library. `winit`, `wgpu`, `cpal` and small utilities for maths, fonts, images and saves are fine.
- **Nothing may depend on the Q key.** The owner's is broken.
- **Spend nothing.** Only GitHub's standard runners. Never the larger paid ones.
- **Say what was tested.** What ran, what was only looked at in a picture, what nobody checked. Never say it works on Windows unless it ran on Windows.
- **Ask first** before publishing a release, posting about the game anywhere, spending money or changing the premise. Pushing to `main` and attaching builds to workflow runs need no question. No pull requests.
- Imported assets must be CC0, MIT or OFL and listed in `ASSET_CREDITS.md`.
- Playable versions go to the owner as a zip in the chat: unzip, double-click the `.exe`, nothing else to install. Send one at each build step or when it fixes something that stopped them, not every version.
- Commit and push after every working step. Read the result of every GitHub run.

## Commands

```
cargo test --workspace                       # everything, including the writing and thousands of nights
cargo run -p the-interpreter                 # play, where there is a screen
cargo run -p the-interpreter -- --pictures out   # draw every screen to out/*.png without a window; more arguments are parts of names, to draw only some
cargo run -p the-interpreter -- --check      # whole nights without a window
cargo run -p the-interpreter -- --quiet      # without voices; --words leaves the picture out as well
cargo run -p the-interpreter -- --listen night.wav   # a minute of a night as a sound file
cargo run -p the-interpreter -- --film DIR 20 reckless 4 12 960   # a piece of a night as numbered pictures and sound: seconds, player, seed, lines already said, width
xvfb-run -a cargo run -p the-interpreter -- --software --try 25   # open the real window on a virtual screen; it plays by itself, takes its own graphics card away and minimises itself on the way, and fails if nobody says a line in 20 seconds or the picture does not come back
cargo run --release -p interp_stage --example draw -- WHAT FILE.png   # the picture alone, see docs/STAGE.md
cargo run --release -p interp_acting --example view -- gestures|night|moods ...   # the acting alone, described at its top
cargo build --release -p interp_sim && target/release/lab check content   # see docs/CONTENT.md for the rest
tools/windows-build.sh OUT.zip               # the zip for the owner, from the last commit
tools/privacy-check.sh                       # the whole history
gh api repos/umberile/the-interpreter/actions/runs   # `gh auth status` fails, this works
```

Set `INTERPRETER_SAVES` to a folder to keep saves, settings and the sculpted people (33 MB) somewhere else.

`tools/windows-build.sh` makes the same file on every machine. The `package` job on GitHub builds it too and `run-package` runs it on Windows. Before sending a zip, compare the sha256 the script prints with the one in the `package` job's log: if they are equal, that exact file has run on Windows (with Microsoft's software driver, not a real graphics card). Artifacts cannot be downloaded from here, but logs can be read.

Building on Linux needs `libasound2-dev`.

Shaders must also compile with the old compiler of Direct3D, which only the Windows machine on GitHub can say. It cannot store to a component of a vector by a changing index, and it unrolls loops that sample with derivatives.

## Where things are

- `crates/sim`: the simulation, content format, checker, automatic players and the `lab` tool. No dependencies.
- `crates/sound`: the two languages, the voices, the sounds of the room, the mixer. Made from arithmetic.
- `crates/gfx`: glyphs, text layout, shapes, graphics card.
- `crates/stage`: the room and the two people as a linocut. Given a `View`, it prints it. `docs/STAGE.md`.
- `crates/acting`: what the two of them do with a night: given a moment and a time, both poses and the things in the room.
- `crates/game`: the window and screens. `build.rs` picks up everything in `content/`. `window.rs` opens the window, draws it and gets over a lost graphics card, `system.rs` talks to Windows (messages, `crash.txt`), `save.rs` keeps the night, `backdrop.rs` is where the picture goes behind the page, `room.rs` the page over the picture, `text.rs` the look without one, `book.rs` title, introduction, settings and ending.
- `docs/CONTENT.md`: how to write a night.
- `mockups/`: the three style studies. Not part of the game.

## Decided

- **Art style: linocut** (`mockups/linocut`), chosen by the owner from the three. Black ink on warm paper, one amber, the red of the recorder light. The other two mock-ups are kept only as history.
- **Colours**: his language is amber, hers paper white, everything that belongs to neither a duller grey-brown, and red only for the recorder and for things going wrong. Your own words have the colour of whoever they are for.
- The picture is printed about twelve times a second and the page over it sixty times.
- What a player wants to say is never said by accident: once choices are there, nobody may have pressed anything for 1.2 seconds before a press can say something, unless something was chosen first. The pages that say how a night ended are protected the same way.
- A minimised window lets the night rest: voice, room and time stop and go on from there. Behind other windows everything goes on.
- A finished night stays saved until something is said in another, so that its ending can be read again. The one before is kept as well.
- Inspector's country and language: Hask, Haskan. Prisoner's: Velua, Veluan.
- The inspector is a woman in her late fifties. The prisoner is a man in his forties.
- Speech is first person both ways ("I was at the landing"), so a faithful translation reads the same as the original and only its colour changes.
- The owner played the first night as plain text and said: **lying is fun**. So the premise stands without pictures, and the room, the two people and their voices may support it but never get in its way.
