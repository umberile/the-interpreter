# Carved figures

`room.png` is the moment in the brief. `expressions.png` is the same two figures under the same lamp, drawn by the same code with only the numbers in `Params` changed. Everything in both is made by the code in `src/`; the only thing brought in is the font (see `CREDITS.md`).

## How it works

1. **Sculpting (`head.rs`, `hand.rs`, `body.rs`, `props.rs`).** Every shape is a distance field: skull, brow shelf, cheekbone, jaw and nose are separate masses joined with soft or hard unions. The field becomes a mesh, and occlusion and edge wear are baked into it.
2. **Carving (`mesh.rs`).** The surface is divided into patches a chisel could have cut, and each patch is pulled flat with a slight tilt and hollow. Patches are small round the eyes and mouth and large on the forehead and jaw, and never cross from skin to hair. This is where the look comes from.
3. **Face (`face.rs`).** Twenty controls: brows inner, outer and frown, mouth corners up and down (all left and right separately), cheeks, jaw, press, sneer, chin and others. Each is baked as a difference per vertex, wrinkles included. Eyelids are separate shells that turn round the eyeball. Teeth and tongue are separate too.
4. **Hands (`hand.rs`).** The hand's field depends on its finger angles. Each of the eight poses is sculpted in its own right and the skinned mesh is corrected towards it, so knuckles stay knuckles. Poses can be mixed.
5. **Body (`rig.rs`).** 56 bones for each figure. The wrists are placed on the table and the arms follow, so leaning, breathing or lifting a shoulder does not drag the hands. A pose is a pure function of `Params`: breath, lean, twist, shoulders, head turn, nod and tilt, gaze, lids, blink, twenty face weights, hand poses, wrists.
6. **Drawing (`*.wgsl`).** A compute pass deforms the meshes. Then: shadow maps for the lamp (soft, softer with distance) and for the light from the door, one geometry pass, one lighting pass (warm light bleeding round skin, felt fuzz, light thrown back by the table, wet eyes, haze), glass, depth of field, bloom, grade, grain. Grain, paint, stubble, felt and table are computed in the shader; there are no textures except the clock face and the photograph, which the code also draws.

The stills average 24 slightly shifted frames for clean edges and shadows (16 in the sheet). The game would do that over time, which is easier than usual because the view never moves.

## Cost

Measured here, on a software driver using four busy processor cores, for one frame at 1920x1080. These figures only show where the work is. **It has not run on a real graphics card, so 60 frames a second is not proven.**

| Pass | ms, software |
| --- | --- |
| Deform | 145-187 |
| Shadow maps | 510-567 |
| Geometry | 360 |
| Lighting | 336-380 |
| Glass and depth of field | 856-960 |
| Bloom and grade | 68-78 |

The scene as drawn: 2.66 million triangles, 8.3 million more in the shadow maps, 74 MB of face and hand data. That is more than an ordinary laptop should be asked for. What I would change for the game, in this order:

- **Coarser meshes.** Tried: `room q=1.7` cuts each head from just under 500 thousand triangles to about 165 thousand, the scene to 1.4 million, the shadow maps to 3.7 million and the face and hand data to 25 MB. Side by side, the crops of his face and hands looked almost the same. The props can shrink more, since none has been reduced yet.
- **Depth of field.** The room behind never changes, so its blur can be kept, and the rest done at half size. Not tried.
- **Shadows.** Keep the shadows of things that do not move and redraw only the figures. Not tried.
- **Haze and contact shade at half size.** Not tried.
- A setting that turns off haze, glass refraction and depth of field for slow machines.

I expect that to fit on integrated graphics, but it is a judgement and the first thing to test if this style is chosen.

Sculpting takes about 100 seconds here, so the finished meshes must be built in advance and shipped with the game: about 65 MB with the coarser meshes, before compression.

## What was checked

- Rendered and looked at: both pictures, close-ups of faces and hands, head turns of 32 degrees each way, nod up and down, blink, jaw, sideways gaze, one-sided expressions, and all eight hand poses on his hands.
- Not checked: movement. No animation has been played, only separate poses, so shimmer in the shadows and the way poses blend are unknown. Never run on Windows or on a real graphics card.

## Running it

```
cargo run --release -- room s=24 out=room.png
cargo run --release -- expr s=16 out=expressions.png
cargo run --release -- view c=0 yaws=-37,0,40 hyaw=30 BrowInL=1 blink=0.5 out=look.png
```

`c` is 0 for the prisoner, 1 for the inspector. Any face control can be given by name. Finished meshes are kept in the system's temporary folder, or in `CARVED_CACHE`. `TIMES=1` prints the time of each pass.
