# How the picture is printed

`crates/stage` draws the room and the two people in it as a linocut. It knows nothing about the night: it is given a
`View` and prints it. The same view always gives the same print.

## Using it

```rust
let sculpting = Sculpting::start();             // about three seconds on other threads
sculpting.progress();                           // 0 to 1, for the title page
let mut stage = Stage::with(&gpu, sculpting.finish());
stage.resize(&gpu, width, height);              // whenever the window changes
stage.quality(&gpu, Detail::Auto);              // or Detail::Fixed(Quality::Medium); Auto draws for a moment

// about twelve times a second:
stage.ask(&View { people, holds, room });       // the same view as before costs nothing and prints nothing
// every frame of the window:
stage.work(&gpu);                               // one of the three steps of a print, if there is one to make
stage.show(&gpu, &target, format, glance, veil);
```

- `people` are two `Pose`s, prisoner first. `holds` is what each hand holds, own left first; hands close on it.
- `Room` is the rest: clock, recorder and reels, lamp, far lamp on the water tower, steam, ink on the chin, lines on the
  pad, and a list of `Thing`s, each off or on with a `Place` (a matrix and an amount: how far the folder is open, the
  page turned, the sheet folded). `Room::tick(dt)` moves what moves by itself.
- `glance` goes from -1 to 1 each way and slides the print inside its margin. `veil` inks the picture over for menus.
- `stage.spot(p)` says where a point of the room is in the window. `stage.lower(&gpu, part)` keeps more of the window
  dark for text; a fifth is the default.

## How a print is made

1. **Bending** (`work.rs`, `body.rs`). A helper thread moves the points of both people, one print ahead. They are in four
   groups (trunk, head, two arms), and a group whose numbers did not change is neither bent nor sent.
2. **Shadows** (`press.rs`). Five square maps round the lamp. A part is drawn only into the maps it can fall in.
3. **Carving** (`carve.wgsl`). Every sample gets its cut: how much of the black and of the amber block is taken away.
   Marks are fixed to skin and cloth, so they move with them. Only the light slides over them.
4. **Contours and paper** (`print.wgsl`). Edges are looked for, spread over a grid of half the size, and cut as lines with
   a width of their own. Then the inks are laid on: black, amber, paper, and red last.
5. **Showing** (`show.wgsl`). The finished print is laid under the window.

Shadows, carving and paper are one step each, made in three frames of the window. The old print stays up until the new
one is whole.

## What it costs

Measured on this project's build machine: four shared cores, no graphics card, the software driver llvmpipe, a window of
1920 by 1080 with its margin (2.42 million samples at one a pixel). Other programs were running, so repeated runs differ
by up to a factor of two; the best of each is given.

| Step | Before | After | Because |
|---|---|---|---|
| Bending both people | 37 to 50 ms, on the window's thread | 8 to 11 ms from nothing, 1.5 ms a print, 0.5 ms for a head | groups, no search for fingers that are already closed, several cores, on the helper |
| Sent to the card | about 23 MB | 4.4 MB when all moves, 0.8 MB for a head, nothing when nothing does | what never changes is sent once |
| Shadows | 300 to 330 ms | 38 ms | 213 thousand triangles in all five maps instead of 703 thousand in each |
| Carving | 540 to 595 ms | 204 ms | one program for each material, noise from a small texture, then a wider mesh (240 ms without it) |
| Contours and paper | 250 to 340 ms | 114 ms | half-size grid |
| Whole print | about 1,270 ms | about 360 ms | |
| Triangles | 703 thousand | 451 thousand | points 2.6 mm apart on a face instead of 2; no difference to see |
| Textures | 84 MB for the shadows alone | 73 MB in all | smaller formats |

Tried and left out: not drawing triangles that face away. It saved nothing here and broke the mirrored hand.

On the window's own thread a frame takes 0.3 ms and at worst a few milliseconds, not counting what the driver does.

| Quality | Samples | Shadow maps | Textures | Here |
|---|---|---|---|---|
| Low | up to 800 rows, enlarged | 1024 | 38 MB | 235 ms |
| Medium | one a pixel up to 1440 rows | 1536 | 73 MB | 360 ms |
| High | four a pixel where that is at most 12.5 million | 2048 | 188 MB | 800 to 1,200 ms |

### A real card: an estimate, not a measurement

Counted from the programs, a sample takes about 12 texture reads in carving, times whatever is drawn over it, 13 to find
and spread contours, and 18 to 34 for the paper. Call it 60, or 145 million reads for a Medium print. A weak integrated
card manages about 8 thousand million reads a second in practice. That makes some 18 ms a print, 5 to 8 ms for each of
its three steps, and about a fifth of the card's time at twelve prints a second. `show` adds one read a pixel at rest
and nine during a glance. **Nobody has run this on a real graphics card yet.** `Detail::Auto` measures the machine it is
on and takes the finest quality whose steps all stay under 12 ms and whose print stays under 28 ms.

## Looking at it

```
cargo run --release -p interp_stage --example draw -- WHAT FILE.png
```

`room`, `props`, `heads-left`, `heads-right`, `hands-left`, `hands-right`, `holds-left`, `holds-right`, the strips
`turn`, `nod`, `lean`, `speech` (twelve prints that follow each other, and under them the differences; 0 or 1 at the end
picks the person), `sizes` and `bench`. `STAGE_QUALITY`, `STAGE_SIZE`, and `LINO_VIEW=1` for the shapes in clay.
