# Linocut: how it works and what it costs

Block print by lamplight: black ink on warm paper, one amber spot colour, the red of the recorder light.
Nothing here is a picture or a model file. Every shape comes from the code in `src/`; only the font is imported.

```
cargo build --release
linocut room room.png             # the main picture
linocut sheet expressions.png     # six states each
linocut motion motion.png         # one control at a time: turns, nod, blink, speech, lean
linocut crop out.png print 380,560,480,360 2   # any part of the room, enlarged; clay, flat or print
linocut study p out.png           # one head under six lamps: clay above, its light shapes below (p or i)
LINO_SS=1 LINO_MESH=1.45 linocut room rt.png   # the lighter setting meant for real time
```

`face-crops.png` is the two faces cut out of `room.png` and enlarged three times.

## The technique

1. **Sculpt, once at start-up.** Heads, hair, clothes and hands are signed distance functions in centimetres
   (`head.rs`, `hand.rs`, `cast.rs`), turned into meshes. Heads are built from planes: temple, side, front of the
   cheek, jaw. Sleeves are tubes whose folds follow the bend of the arm.
2. **Work out the light shapes, once at start-up** (`light.rs`). For 13 lamp directions around each head and 4 heights,
   every point gets a tone from the smoothed form and the shadow it lies in. Then small islands are removed at the two
   tones where black turns to amber and amber to paper. The face falls into a few large connected shapes instead of
   speckle. While it runs, the lamp's direction as seen from the head blends the nearest four, so the shapes slide when
   the head turns.
3. **Pose, every frame.** `Pose` in `chr.rs` is the whole interface to a character: head yaw, pitch and roll, neck,
   inner and outer brow, frown, lids, gaze, mouth corners, width, jaw, lips, cheeks, nostrils, shoulders, lean, breath,
   and for each arm a wrist position, a direction and a hand pose. Ten hand poses exist and any finger can be set by
   angle. Fingers close by themselves on the table or on the other hand, thumb and forefinger close on the pencil, the
   eyes aim at a point in the room, and the elbow swings so that no wrist bends further than a wrist does.
4. **Carve.** Tone sets how wide a gouge mark is cut, along directions fixed to the form. One threshold cuts the black
   plate, a second one the amber plate. Tone itself is never shown.
5. **Draw** (`rib.rs`). Marks that carry the drawing are placed by hand on the surface as thin strips: strands of hair,
   stubble, seams, the ribs of the sweater, the cords of the neck, knuckles, nails, scars. Each swells and tapers, grows or
   shrinks with the light, and bends with the skin. Brows, folds and wrinkles are strokes in a distance chart, and
   each group fades in with its expression. The eyes are drawn by the shader from numbers, so a blink is one number.
6. **Print.** Outlines grow heavier on the side away from the lamp, and turn into a light cut where black meets black.
   Then the plates are laid down slightly out of register, with ragged edges that differ by material.

## Real time

**Not measured on a real graphics card.** Only a software Vulkan driver (llvmpipe) on four shared, busy cores was
available, so the times below only compare the two settings. Whether it can hold 60 fps on a laptop is an estimate.

| | picture setting | lighter setting |
|---|---|---|
| triangles, whole scene | 704,346 | 383,340 |
| samples per pixel | 4 | 1 |
| frame, software driver | 2 to 5 s | about 1.0 s |
| posing both characters, on the processor | about 50 ms | about 37 ms |
| sculpting and light shapes at start-up | about 5 s | about 3.5 s |

At full size the lighter setting looks nearly the same: edges are rougher and the thinnest lines break up.

As written, this would **not** reach 60 fps. The game needs these changes, none of them made yet:

- Move posing to the graphics card. It is per-vertex work and the 37 ms alone is over the 16.7 ms budget. The closing of
  fingers is a search and should run only when a hand changes its pose, not every frame.
- Keep the room, which does not move, in a cached picture, and redraw only the two people and what they cover.
- Draw shadows only for the parts each shadow map can see. Now everything is drawn into all five 2048 x 2048 maps.
- Find contours at half size. The search is now four full-size passes.
- Keep the sculpted meshes and the light shapes in a file, or show a title while they are made.

Memory for shadow maps is about 80 MB now and can be halved.

## What was checked

- Ran: every picture in this folder, on Linux with the software driver.
- Looked at: the room at full size, at a quarter, and in enlarged crops of both faces and all four hands; the twelve
  states also at 150 pixels high without their labels.
- Not checked by anyone: a real graphics card, Windows, and **the marks in motion.** They are fixed to skin and cloth, so
  they should not swim, but the light shapes slide over a turning face, and the ragged edges and grain are fixed to the
  screen. Drawing at 8 to 12 pictures a second may suit the style better than smooth movement. Only stills were made.
