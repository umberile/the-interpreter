# Gouache

A painted theatre poster that is really two sculpted people under one lamp.

## How it works

1. **Sculpt.** Heads, hands and jackets are written as solid shapes in Rust (`src/head.rs`, `hand.rs`, `body.rs`): heavy rounded blocks for him, tall narrow wedges for her. Each face also has hand-placed planes (brow, cheekbone, side of the nose, jaw), so the lamp cuts the same clean shapes a painter would choose. The shapes become meshes once, when the program starts. No model or picture is imported.
2. **Rig.** A face is about twenty numbers: head turn, nod and tilt, gaze, each lid, inner and outer brow, frown, mouth corners, jaw, lip press, sneer, squint. A body adds shoulders, lean, sway, twist, breath and two hands. A hand is any mix of eight poses: flat, laid, rest, grip, fist, pencil, claw, open. A small solver then sets the fingers down on the table, closes one hand around the other, or brings the pencil point to the paper. The arm finds its own elbow.
3. **Light, as shapes.** The lamp's real light and shadow are drawn first, off screen. A second pass turns them into a few flat tones, removes scraps too small to be a shape, and draws one ink line where a form stands in front of another. The line sits on the side away from the lamp and fades out towards it. That is the only outline rule for the people.
4. **Paint.** The visible pass reads those shapes and frays their edges with bristles that belong to the skin and cloth. Lids, irises, brows, lips, wrinkles, nails, scars and seams are thin painted shapes riding on the moving surface.
5. **Paper.** One full-screen pass adds uneven pigment, grain and the captions.

`expressions.png` is the same program with other numbers (`scene::state`). Nothing was redrawn for it.

## Running it

    cargo run --release -- room room.png
    cargo run --release -- sheet expressions.png
    cargo run --release -- faces room.png face-crops.png   # enlarges both faces three times from the finished picture
    cargo run --release -- hands hands.png                 # all eight hand poses for both people
    cargo run --release -- turns turns.png                 # heads turned 35 degrees each way, nodded up and down
    cargo run --release -- between between.png             # frames on the way from one mood to another
    cargo run --release -- time                            # cost of posing both people

## In real time

The pictures come from the passes a game would use every frame: two shadow maps (2048 square), a light pass, a shape pass, one scene pass with 4x anti-aliasing, one paper pass.

**Measured**, on a shared 4-core Linux machine with no graphics card, while other work was running:

| | |
|---|---|
| Both people, every layer | 117,000 vertices, 221,000 triangles |
| Sculpting at start | 0.7 to 0.9 s |
| Posing both people, on the processor, two threads | 8 to 12 ms a frame |
| Whole room picture, from start to file, drawn in software | 2 to 5 s |

**Not measured:** any real graphics chip, any frame rate, Windows.

**So 60 frames a second is an expectation, not a result.** A frame has 16.7 ms and posing alone takes more than half of it here. Almost every movement is a fixed weight per point times one of the numbers above, so it can move to the vertex shader; the hand solver stays on the processor. The shape pass is the heaviest one for the graphics chip: it reads about 70 points of the light picture for every pixel of a person. If it is too slow, run it at half size first, then cut mesh detail in the jackets, then the shadow maps, then 4x to 2x anti-aliasing.

**What was looked at.** Still pictures only: the room, the twelve moods, all hand poses, five head positions each, and six frames on the way between three moods. Nobody has seen it move. Bristle marks travel with the skin and cloth and should be steady; the paper grain is fixed to the screen. If edges crawl, step the brush pattern about eight times a second, as hand-painted animation does.

## Still weak

- **His clasped hands coming apart.** Going straight from the clasp to two fists, the fingers pass through each other for part of the way. It needs its own in-between pose, or the hands should part first.
- **Her pencil hand.** The grip reads, but the thumb is cut into small patches of tone and its joint with the palm is vague. Its two ink lines are slightly jagged up close.
- **Hand poses look alike on the table.** Flat, laid, rest and open end up nearly the same once the fingers are set down on the wood, so the eight poses give about five clearly different looks.
- **Him with a pencil** does not work: the fingers tangle around it. Neither picture uses it.
- **His mouth and chin** carry the most small shapes in the picture: stubble, shadow and light meet there, and at full size it is busier than the rest of the face.
- **His white knuckles** in anger and doubt are one hard band, more a stripe than four knuckles.
- **Her neck** is a plain wedge. It shows when she turns fully away or lifts her chin.
- **Profile turns.** At the far end of his turn the far cheek and mouth get thin. Keep him within 30 degrees.
- **His clasp in pure silhouette** is one mass. It reads by the lines and tones inside it.

## Cost in work

A new expression is a few lines of numbers. A new hand pose is one line, then looking. A new person is a new sculpt, new face planes and a wardrobe, which is the expensive part.
