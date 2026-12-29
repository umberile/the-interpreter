# How the picture is printed

`crates/stage` draws the room and the two people in it as a linocut. It knows nothing about the night: it is given a
`View` and prints it. The same view always gives the same print.

## Using it

```rust
// Everything slow happens on other threads: the sculpting, the compiling, the measuring.
let loading = Stage::start(&gpu, &[format], (width, height), lay::LOWER, Detail::Auto);
loading.progress();                             // 0 to 1, for the title page
let mut stage = loading.finish();               // once loading.ready(), or it waits; result() says why there is none
// the same, but the people are sculpted only the first time and then kept in this file:
let people = Sculpting::kept_in(Some(file));
let loading = Stage::start_with(&gpu, &[format], (width, height), lay::LOWER, Detail::Auto, people);
stage.resize(&gpu, width, height);              // whenever the window changes; free, also in the middle of a pull
stage.quality(&gpu, Detail::Fixed(Quality::Medium)); // from the settings; Quality::name() and named() for the file

// about twelve times a second:
stage.ask(&View { people, holds, room });       // the same view as before costs nothing and prints nothing
// every frame of the window:
stage.calm = true;                              // nothing on the page moves: a slow machine may take longer for a bite
stage.work(&gpu);                               // as much of the next print as there is time for; true when one is finished
stage.show(&gpu, &target, format, glance, veil);
```

- `people` are two `Pose`s, prisoner first. Heads were looked at turned by 35 degrees and bent by 20 either way: past
  that nobody has judged them. `lid` 0 is a shut eye. What a face feels is drawn stronger than the skin moves, so half a
  brow or a third of a lid can be seen at 1080 rows.
- `holds` is what each hand holds, own left first: `Hold::Cup`, `ChippedCup`, `Tin`, `Bread`, `Spoon`, `Paper`, `Pencil`.
  The stage closes the fingers and turns the hand so that one sees what it is. It does so **from one print to the next**:
  set it while the hand moves, not while it lies still. Whoever poses the fingers and places the thing himself leaves
  `Hold::Nothing` here and puts the `Thing` where the hand is.
- `Room` is the rest: clock, recorder and reels, lamp, far lamp on the water tower, steam, ink on the chin, lines on the
  pad, and a list of `Thing`s, each off or on with a `Place` (a matrix and an amount: how far the folder is open, the
  page turned, the sheet folded). `Room::tick(dt)` moves what moves by itself. `lamp` 0 leaves the red light and the
  window, and nothing else.
- `Thing::place()` is a good place for each thing alone. Not all of them fit on the table together: the soup stands where
  the letter lies.
- `glance` goes from -1 to 1 each way and slides the print inside its margin. `veil` inks the picture over for menus.
- `stage.spot(p)` says where a point of the room is in the window. `stage.lower(&gpu, part)` keeps more of the window
  dark for text; a fifth is the default.
- `table::TOP` is the board that is drawn, `table::wood` how far a place is from it.
- `stage.trouble` is what went wrong last on the helper's thread, for the log. The picture stays, and the next view is
  bent on the calling thread if the helper is gone.

While the window is being pulled about, the last print stays under it, in the right place and at the right size. New
plates are made once the window has kept its size for 150 ms, and the old print goes only when the new one is whole.

## How a print is made

1. **Bending** (`work.rs`, `body.rs`). A helper thread moves the points of both people, one print ahead. They are in four
   groups (trunk, head, two arms), and a group whose numbers did not change is neither bent nor sent.
2. **Shadows** (`press.rs`). Five square maps round the lamp. A part is drawn only into the maps it can fall in.
3. **Carving** (`carve.wgsl`). Every sample gets its cut: how much of the black and of the amber block is taken away.
   Marks are fixed to skin and cloth, so they move with them. Only the light slides over them.
4. **Contours and paper** (`print.wgsl`). Edges are looked for, spread over a grid of half the size, and cut as lines with
   a width of their own. Then the inks are laid on: black, amber, paper, and red last.
5. **Showing** (`show.wgsl`). The finished print is laid under the window.

These are nine to eleven passes: five shadow maps, the carving, finding the edges, spreading them in two to four steps, the paper.
A frame of the window takes as many passes as fit into a third of it, by what they are known to cost here. A pass that is
too long is made in upright strips, a strip a frame; it comes out the same to the last bit. Where a print would take for
ever like that, as on a computer without a graphics card, a bite may take a fifth of the print but at most 50 ms, and at
most 100 ms while nothing on the page moves (`stage.calm`). The old print stays up until the new one is whole.

When nobody moves, only the places that changed are carved and printed again: the reels, the steam, the hands of the
clock. That is about a fiftieth of the picture, and it cannot be told from a print of the whole.

### So that it looks cut and not computed

- No cut is finer than the paper shows. Where gouge marks would lie closer than five pixels every second one is left out,
  and again: there is ink and paper and no grey between. Thin lines keep a width of a pixel and a half and end in a point.
- Round the back of his skull there is no line. It would close to a hood.
- A head bent low gets a little light back from the table, on mouth and chin, and an eye on the dark side of a face goes
  dark with it.
- The elbow is the middle of all the places it could be, each counted by how good it is. The best alone jumps.

### How fine it is

`Detail::Auto` makes the coarsest print while loading, reckons the others from it, and takes the finest that stays under
28 ms. From then on the card's own clock says what every pass takes (`clock.rs`; nobody waits for the answer). Every
twelve prints that is looked at: over 45 ms a coarser print is taken at once, and what was too much is left alone for ten
minutes. A finer one is tried only after 150 prints. What lies between stays as it is, so it does not go to and fro. A
window that changes its size is reckoned anew.

### Getting ready

Four things: the people (sculpted, or read from `people.bin`), the programs (compiled on up to eight threads), a first
small print, because many a driver finishes its programs only when something is drawn with them, and one to three more to
measure. The bar adds them up by how long they take here.

`people.bin` holds everything `Asset::build` makes, 33 MB. The game keeps it beside the settings, on Windows in
`%LOCALAPPDATA%\The Interpreter`. `build.rs` gives every state of `crates/stage/src/*.rs`, `Cargo.lock` and the target a
number, and the file carries it with its length and a sum. If anything is wrong with it, they are sculpted and it is
written again. Whoever adds something to `Asset` adds it to `put` and `get` there as well; the compiler insists.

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
| A print while only the reels and the steam move | about 360 ms | 24 to 30 ms | only what changed: 2.1 % of the picture |
| Compiling the programs | 250 to 330 ms on the window's thread | none on the window's thread; the longest program 37 to 138 ms on another | one program for each material, four at a time |
| Measuring for `Detail::Auto` | 0.9 to 1.2 s on the window's thread | as long, on another | part of `Stage::start` |

Tried and left out: not drawing triangles that face away. It saved nothing here and broke the mirrored hand.

On the window's own thread a frame takes 0.2 ms, at worst one to three milliseconds and twice 8 ms when others used the machine, not counting what the driver
does. `Stage::start` is ready in 3 to 6 seconds here, and in 1 to 3 when the people come from the disk.

Without a graphics card, in the real game, a window of 1536 by 864 and other programs running: a new picture of the
window every 51 to 57 ms while the room is printed, 130 ms at worst, and 3 to 3.5 prints a second. When every frame waited for a
whole pass that was 54 to 162 ms, 220 to 370 ms at worst, and 1.9 to 3.7 prints a second.

| Quality | Samples | Shadow maps | Textures | Here |
|---|---|---|---|---|
| Draft | up to 600 rows, enlarged | 768 | 21 MB | 160 to 320 ms |
| Low | up to 800 rows, enlarged | 1024 | 38 MB | 230 to 320 ms |
| Fair | one a pixel up to 1080 rows | 1280 | 66 MB | 300 to 450 ms |
| Medium | one a pixel up to 1440 rows | 1536 | 73 MB | 320 to 460 ms |
| High | up to four a pixel, at most 12.5 million | 2048 | 188 MB | 800 to 1,100 ms |

### A real card: an estimate, not a measurement

Counted from the programs, a sample takes about 12 texture reads in carving, times whatever is drawn over it, 13 to find
and spread contours, and 18 to 34 for the paper. Call it 60, or 145 million reads for a Medium print. A weak integrated
card manages about 8 thousand million reads a second in practice. That makes some 18 ms a print, 5 to 8 ms for each of
its three steps, and about a fifth of the card's time at twelve prints a second. `show` adds one read a pixel at rest
and nine during a glance or when a print is enlarged; a machine that needs 150 ms or more for a print reads once.
**Nobody has run this on a real graphics card yet.**

## Looking at it

```
cargo run --release -p interp_stage --example draw -- WHAT FILE.png
```

`room`, `props`, `folder`, `lamp`, `moods-left` (the six strong feelings), `heads-left`, `heads-right`, `small-left` (small changes of a face at the size they
have in the window), `lids-left`, `hands-left`, `holds-left` and the same for `right`, the strips `turn`, `nod`, `lean`,
`speech` (twelve prints that follow each other, and under them the differences; 0 or 1 at the end picks the person),
`sizes` and `bench`. `STAGE_PEOPLE=FILE` keeps the sculpted people for the next time. `STAGE_QUALITY`, `STAGE_SIZE`, `STAGE_HANDS=2` for the far hand as well, `STAGE_LOOK=1` for the
shapes in clay and `2` for the light on them.
