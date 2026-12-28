# The Interpreter: the brief

This is what the owner asked for, kept word for word where it sets a rule.

## The game

You are the interpreter in an interrogation. The prisoner and the inspector share no language, and you are the only person in the room who speaks both. Everything they learn about each other comes through you. You can translate faithfully, soften, leave things out, change a detail or invent. Both of them remember what you told them, so every lie has to fit with what came before and what comes next.

It should feel powerful at first, then turn into the slow dread of keeping two stories straight.

It takes place in one room over five nights, with three people including the player. You come from a border town where both languages were spoken, and neither side fully trusts you. Within the first few minutes the prisoner says a name you know: your brother's. Names sound the same in both languages, so the inspector heard it too, and asks you what was said.

## Rules of the room

1. **Names carry.** The names of people and places are heard by everyone, whatever you say.
2. **People can see.** A long answer can't come out as one word, and weeping can't come out as a joke.
3. **The tape recorder.** The inspector switches it on when something matters, and you can always see its red light. A second interpreter checks the tape before the next night.
4. **Evidence arrives.** Between nights, letters, reports and photographs can back up what you said or break it.
5. **The inspector is learning.** From the third night they pick up words from your translations. If you mistranslate a word, they learn it wrong, which can protect you later or hang you.
6. **Nobody reads minds.** Suspicion always comes from something a person heard, saw or read. When a lie is caught, the game shows exactly which things conflicted.

How it plays:

- A line arrives in short pieces. For each piece you say it as it is, soften or sharpen it, leave it out, or change it to one of a few written alternatives. You see the whole sentence before you speak it.
- A notebook shows what was really said and what you told each person.
- There is no suspicion meter and no timer. Show suspicion through behaviour: a question asked twice, a note written down, the recorder clicking on.
- Being caught has consequences, but it isn't an automatic game over. Endings follow from what each person believes by then, not from a score or one last choice.
- If the player finds a lie nobody planned for and it holds up under the rules, it works. Never block it.

## The engine

Written for this game: the conversation and belief simulation, renderer, text layout, animation, sound synthesis and mixing, interface, saving and content tools. No existing engine or framework, and no ready-made rendering, interface, audio or dialogue library. Nothing reused from the owner's other games.

Rust. Thin layers that only talk to the system are fine (`winit`, `wgpu`, `cpal`), plus small utilities for maths, fonts, images and save files. Build only what this game needs.

The belief simulation is the heart of it:

- Lines are written by hand, but each piece also carries its meaning as data: what it claims, and in what tone.
- Each character keeps what they believe, how sure they are, and the moment it came from. Contradictions are found by logic, not scripted line by line.
- What a character says next is chosen from the written lines by what they believe and want.
- It runs without a window, and the same choices always give the same result.
- There is no AI model in the game, and it never needs the internet.
- A content checker runs with the tests and finds dead ends, missing replies, lines nobody can reach, and facts that contradict the true story.
- Automatic players (honest, reckless, careful, random) play whole nights thousands of times. Every accusation must trace back to its cause.

## Look and sound

- The view is fixed, from your chair: prisoner on the left, inspector on the right, lamp and tape recorder between them. You can glance around, but this is not a walking game.
- Stylised, with strong light and shadow and few colours. Each language has its own colour in the text.
- The people carry the game. Faces, hands and posture must show fear, doubt and patience from across a table. Low-quality characters are not acceptable: solve this early, and choose a style that can be done really well in code over a realistic one that can't.
- Two invented languages with their own sounds and rhythm, and synthesised voices. The words on screen are English. Names should be recognisable in the speech.
- All assets made in code. Anything brought in must be CC0, MIT or OFL, and listed in `ASSET_CREDITS.md`.

## Writing

- Lines are short and specific, and each person sounds like themselves.
- The inspector is intelligent, polite and tired, not a brute. The prisoner is no saint and may be guilty. Neither side is simply right.
- Violence stays outside the room and is never shown.
- The countries are invented and don't stand in for real ones.
- What really happened is decided before the first night is written, and kept in `docs/STORY.md`, with a spoiler warning at the top.
- The owner is going to play this, so solutions and later story turns stay out of messages to them.

## What to build, in order

1. **The first night as plain text in a simple window**, running on the real simulation. The question it answers is whether lying is fun without any pictures. If the owner says it isn't fun, fix that before anything else.
2. **The room, the two people and their voices**, in the style the owner picked from three mock-ups.
3. **The first night, finished:** 15 to 20 minutes, at least three clearly different ways for it to end, a menu, saving, and settings for text size, volume and display mode.

Stop there and wait until the owner has played it. Nights two to five come after that.
