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

## Decided

- The owner chose nothing yet about the art style. Three mock-ups are being made.
- Inspector's country and language: Hask, Haskan. Prisoner's: Velua, Veluan.
- The inspector is a woman in her late fifties. The prisoner is a man in his forties.
- Speech is first person both ways ("I was at the landing"), so a faithful translation reads the same as the original and only its colour changes.
