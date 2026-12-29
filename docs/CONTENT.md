# Writing a night

Content is plain text, one thing per line, indented under what it belongs to.
`#` starts a comment. The best small example is
`crates/sim/tests/fixtures/practice.txt`.

```
cargo build --release -p interp_sim
target/release/lab check content          # everything wrong with the writing
target/release/lab stats content 2000     # thousands of nights by each kind of player
target/release/lab show  content reckless 7   # a whole night, with the reason for each line
target/release/lab play  content          # play it in a terminal
```

`lab check` must say 0 unreadable and 0 faults before anything is committed.
Instead of a folder, files can be listed with commas between them.

## The world

```
person odile "Odile"
place village "the village"
place mill "the mill" in village
place coast "Port Osk" also "Osk"
time monday "Monday night"
thing goat "the goat"
atom yes

relation one  where(person, time) : where {0} was on {1}
relation many owes(person, person) : whether {0} owes {1}
relation one  left(person) clock : when {0} left

rule if where(?p, ?t) = mill and where(?r, ?t) = mill and ?p != ?r then saw(?p, ?r)
rule if seen(?p) = ?a and left(?p) = ?b and ?a + 30 < ?b then ...

truth where(odile, monday) = mill
```

- A person or place whose display name starts with a capital is a **name that
  carries**: everyone at the table hears it, in both languages. `also` adds other
  spoken forms. `unnamed` turns it off.
- `in` makes a tree. A vaguer value never clashes with a sharper one inside it.
- `one`: two different values clash. `many`: values pile up, only `not` clashes.
- `clock` relations hold a time such as `23:40`.
- A relation without `= value` means yes. `not CLAIM` is the opposite.
- `truth` is what really happened. Papers and speech are checked against it, so
  anything untrue has to be marked `lie`, `mistaken` or `wrong`.

## The night

```
night "Practice"
  clock 22:00
  intro One paragraph shown before the night begins. May be repeated.
```

## What people want

```
want inspector learn_where 8
  until told where(tam, monday)
  more 3 when asked where(tam, monday) >= 1
  less 4 when suspects interpreter >= 5
want prisoner keep_quiet 6
  learn owns(goat)
```

Strength runs from 0 to 15. `learn P` is satisfied when they *know* it, from
anywhere, including a paper they have already read. `until told P` is satisfied
when they have heard it said. A line that serves only satisfied wants is not said.

## Papers, pictures, memories

```
paper report "the village report" "the constable"
  known inspector
  sure 60
  - A man was seen at the mill on Monday.
    claim where(tam, monday) = mill
picture photo "a photograph" "the coast guard"
  - Two men at a gate. The taller one is laughing.
    claim knows(tam, odile)
memory tam_remembers
  known prisoner
  - The wheel was turning.
    claim where(tam, monday) = mill
```

`known` says who starts the night having read it. A line can put it on the table
with `shows report`. Papers are in Haskan, so only the inspector learns from
them; anyone can look at a picture. `wrong` marks a paper that lies.

A memory is what someone truly knows. **Give the prisoner a memory for every fact
his lines state**, and the inspector one for what she knows from her own life.

## A line

```
line p.where
  by prisoner
  answers where(tam, monday)
  when not said where(tam, monday)
  - I was at the mill.
    claim where(tam, monday) = mill
    soft: I was about the village.
      means instead
      claim where(tam, monday) = village
    sharp: I was at the mill. Write it down.
    alt: I was at the barn.
      claim where(tam, monday) = barn
  - Odile can tell you.
    claim where(odile, monday) = mill
    soft: Somebody can tell you.
      means nothing
  +
    alt: He is tired.
      act plead
  quiet: Say less.
    act coach
```

- `-` is a **piece**. The player keeps it, softens it, sharpens it, leaves it out,
  or says one of the `alt:`s instead. **Each piece must make sense alone**, and so
  must every combination.
- `+` is an opening: a gap where the player may add something nobody said.
- `soft:` and `sharp:` mean the same as the piece. Write `means nothing` when the
  softening loses the fact, or `means instead` followed by what it now says.
- `quiet:` is said under the breath to the *speaker*, in their language. The other
  one hears that something was said, and any names in it.
- Speech is first person both ways. The interpreter saying "I was at the mill"
  speaks as him. "He says" and "she wants" step out of the role; use them for
  softenings and asides, where that is the point.

A line spoken **to the player** has `by inspector to interpreter` and replies:

```
line i.name
  by inspector to interpreter
  on clash name,added
  again
  urgent
  - He said {name}. You did not.
  reply: It is a common name here.
    excuse common
    honest
  reply: It is a place.
    excuse place
```

One reply should be `honest`: the straight answer. The same `excuse` twice is
noticed. Without replies, a line `to interpreter` is translated like any other
(the prisoner asking you something, which she then hears about).

### What a text can mean

| | |
|---|---|
| `claim C` / `maybe C` | It is so. / It may be so. |
| `ask SLOT` | Wants this answered. |
| `said C` | "You told me that C." The listener can tell if they never did. |
| `deny C` | "I never said that C." |
| `act X` | threat offer thanks insult refuse plead coach warn comfort greet dodge accept apology |
| `excuse KIND` | The interpreter explaining a mistake. Any word. |
| `yes` / `no` | Plainly a yes or no. A nod or shaken head can contradict it. |
| `tone X` | plain gentle cold hard pleading bitter warm afraid mocking formal |
| `show X` | weeping laughing nodding headshake trembling anger pointing. Seen by everyone. |
| `feel F N` | What it does to whoever hears it: trust fear anger hope grief respect tired |
| `remember FLAG` | The listener remembers that this was said. |
| `settles SLOT` | Only for replies: your answer to this clears it up. What does not fit about it is dealt with, and whatever they believed against what you say here is dropped. |
| `lie` / `mistaken` | Untrue and the speaker knows it. / Untrue and they do not. |

Look clashes with tone: weeping against mocking, cold, hard or formal; laughing
against pleading or afraid; trembling against mocking or warm; anger against
gentle, warm, pleading or thanks; nodding against `no`; headshake against `yes`.

### When a line can be said

| | |
|---|---|
| `when COND` | All must hold. |
| `answers SLOT` / `answers anything` | A reply to that question, or to one nobody planned for. |
| `on clash KINDS ...` | About one thing that does not fit and has not been raised. Narrowed down as under Conditions. |
| `on unanswered [SLOT]` | About a question that got no answer. |
| `serves WANT` | Only while the want is open. Several may be listed. |
| `urgent` | Before anything else. |
| `idle` | Only when there is nothing better. |
| `again` | May be said more than once. |
| `accuses` | Accuses the interpreter. Must be `on clash`. The game shows both sides. |
| `holds` | The speaker keeps the floor and speaks again next. |
| `rank N` | Nudges it up or down among equals. |

The line with the highest score is said:

```
tier * 100 + strongest want * 40 + rank * 40 + (conditions + answers, at most 6) * 10

tier: idle 10, plain 30, answers anything 40,
      about a clash, an unanswered question, or something just heard 50,
      answers this question 60,   urgent adds 30
```

After someone speaks, they go on only if they have an `urgent` line (or the last
one `holds`). Otherwise the other person speaks. If the other has nothing at all
to say to a question, that is a silence, and the first one notices.

A word with the interpreter in between answers nobody: a question that was put to them
is still there afterwards, and is answered then.

### Conditions

They look only into the speaker's own head, never the player's.

```
knows P            believes P [sure 60]
told P             they have heard it said           said P   they have said it themselves
latest P           of all they have heard about this, from either mouth, the last was P
clash KINDS [on SLOT] [except SLOT] [of NAME] [about WHO] [fresh] [paper|spoken]
asked SLOT >= 2    unanswered [SLOT]
heard NAME         after LINE         seen ITEM      remembers FLAG
feels fear >= 3    suspects interpreter >= 4         accused >= 1
mute >= 3          lines in a row of which you passed on nothing at all
passed < 1         lines so far of which you passed on anything
turn >= 10         clock >= 23:00     tape on        wanting WANT
just claim P       just act X         just name [N]  just asked [SLOT]   just voice
just tone X        just excuse        just accused
not COND           COND or COND
```

`P` is a claim that may have gaps: `where(tam, _)`, `where(tam, monday) = _`.
`just ...` is about the last thing they heard, and makes the line a reaction.
So does `mute`: everybody at the table can hear when you say nothing.
`just tone X` is how you put it: the tone of any piece you just passed on. It is what
makes a harder or a softer wording felt by whoever it was said to. `just excuse` is an
answer of yours that explained a mistake away, `just accused` is any answer of yours to
an accusation. An answer that owns up has `act apology`, a rude one `act insult`, so that
the three can be told apart: `just voice` with one of these, or with `just excuse`.
In endings only, `inspector: COND` and `prisoner: COND` look into either head.

For something that is told both ways in one night (he is dead, he is alive; this is
his name, no, that is), use `latest` everywhere and never a flag or `told`, or they
will go back to what they have already dropped. `latest` counts what follows from
the words by a rule with a single `if`, so "three days ago" can mean "alive".
What was told and later denied (`deny`, passed on) no longer counts for `latest`. That is
how an ending leaves out a lie that has already come back.

`on` and `except` may be repeated: about any of these, and about none of those.
With a value, as in `on where(clerk, now) = nowhere`, one of the two sides has to
say so.

### What happens as a line is said

`shows ITEM`, `tape on|off`, `marks FLAG` (the speaker remembers), `moves FEEL N`
(the speaker's own feeling), `turns away|back`, `ends`. A beat can have all of these
but the last.

Whoever has turned away says nothing and shows nothing until a beat of theirs says
`turns back`. The other has the table meanwhile. If the other doesn't use it either,
it is over by itself.

`remember` belongs to a text and is for whoever hears it: under a translated piece, the
listener, under a `reply` whoever asked, under a `quiet` the speaker. An option that
claims nothing should at least be remembered, and the flag then needs a beat, a line or
a paragraph that uses it. **An option nobody ever answers is a button that does
nothing.**

### Quoting the night

Inside words: `{a}` `{b}` the two sides of the clash, `{heard}` the side the
interpreter spoke, `{paper}` the side that was written, `{title}` its paper,
`{voice}` what the interpreter said for themselves, `{name}` the name,
`{asked}` the question that got no answer, `{own}` what the speaker last said
about this, `{told}` what the listener was last told about it, `{slot}` what it is
about, in words ("where Tam was on Monday night").
Where several things together led to one side, `{a}` and `{b}` give the last of them.

In meanings: `$a $b $heard $paper $voice $own $told $asked`, as in `said $heard`.

`{own}`, `{told}` and `{asked}` must be a piece on their own. A line whose quotes
cannot be filled is not said.

## Things that do not fit

| Kind | Noticed by the listener when | Blames |
|---|---|---|
| `facts` | two things cannot both be so | whoever said them |
| `name` | a name was said that you left out | you |
| `added` | you used a name that was not said | you |
| `short` `long` | your version took far less or more time | you |
| `look` | what they saw does not fit what you said | you |
| `astray` | the question they asked was not answered | the other, then you too |
| `misquote` | "you told me ..." about something they never said | you |
| `denial` | the other denies something you told them they said | you |
| `mine_name` `mine_length` | *their own* words came out with other names, or the wrong length | you |
| `sidetalk` | you spoke under your breath and did not explain | you |
| `excuse` | the same excuse twice | you |

`name`, `added` and `mine_name` need lines of their own. "He said {name}, you did
not" is only true of the first. In `added` *you* said it and he did not. In
`mine_name` it was in the speaker's own words, or you put it there.

## Behaviour

```
beat i.note
  by inspector
  on clash name,short fresh
  when feels tired >= 2
  every 2
  does note
  text She writes something down.
  text She writes for longer than the answer took.
  tape on
```

Shown after someone hears something. `every N` turns; without it, once. Several
`text`s take turns. This is how a player sees doubt before it becomes a question,
so **every kind of clash must show**.

The first beat of a person that fits is the only one shown, in the order of the file.
So the particular ones come first, and those that react to `just ...` before those that
wait for a flag.

If each text has a gesture of its own, write them in pairs. `by`, `when`, `on`, `every`
and what the beat does stand before the first text and hold for all of them:

```
beat i.facts
  by inspector
  on clash facts fresh
  every 3
  does reread
  text She turns back a page, reads it, and turns forward again.
  does glance
  text She looks at you a little longer than the answer took.
```

`does` says what the figure at the table plays. Give every beat one of these (the
text may say more than the figure can show):

| | |
|---|---|
| with paper | `note` writes, `reread` turns back a page, `folder` opens or looks into it, `slide` pushes something across, `fold` folds paper in three, `pencil_down`, `tap` with pencil or finger, `count` on fingers |
| eyes | `glance` at you, `stare` at you, `watch_mouth` yours while you speak, `look_across` at the other, `look_down`, `look_window`, `look_tape`, `look_paper` |
| body | `lean_in`, `lean_back`, `sit_up`, `shift` in the chair, `freeze`, `shrug`, `nod`, `shake_head`, `wince`, `whisper` leans towards you |
| hands | `hide_hands`, `open_hands`, `point`, `rub_knee`, `touch_chin`, `rub_eyes`, `cover_face`, `glasses` takes them off and cleans them, `warm_hands` at the lamp, `push_away` |
| table | `drink`, `eat`, `kettle` turns to the stove, `pour`, `tape` reaches for the recorder |
| feeling | `smile`, `laugh`, `weep`, `anger`, `sigh` |

What the figure needs to know beyond the word it takes from the text:

- `count` shows the number the text names ("two", or "all the fingers").
- `slide` moves the first thing the text names that is on the table (tin, cup, bread,
  shoes, receipt, slip), or else the last one that was put there. "to you" and "away from
  you" are understood. A cup comes back by itself, everything else stays where it was pushed.
- An `item` becomes a thing on the table by a word in its title: note, page, statement,
  letter, receipt, bill, slip, form, card, unsigned, typed, report, order, certificate, tin,
  lid, shoes, soup, bowl, bread, loaf. Anything else is a sheet of paper. Bread also comes
  with the words "There's bread" or "some bread".

He has no pencil, no papers and no spectacles. By him `glasses` rubs his eyes, `reread` looks
at the paper, `kettle` looks across, `note` follows something on the wood with a finger,
`pencil_down` lays his hands flat, and `folder` reaches for it and thinks better of it.

## Endings

```
ending trusted "The mill"
  rank 2
  when inspector: believes where(tam, monday) = mill
  when prisoner: feels trust >= 3
  para She thanks you.
  para The recorder was running.
    only tape on
```

The highest rank whose conditions hold. One ending must have no conditions.

Paragraphs that several endings need are written once, before the first ending that
uses them. Of a group only the first paragraph that fits is shown, so the heaviest
stands first:

```
shared page
  para The page has him alone that night. He had told you there were two of them.
    only inspector: told at_mill(odile) = no
    only prisoner: said at_mill(odile) = yes
  para There is a question mark next to the time.
    only inspector: suspects interpreter >= 4

ending trusted "The mill"
  para She thanks you.
  use page
```

This is where a lie that was believed is paid for: `inspector: told` or `latest` for
what she took from you, `prisoner: said` for what he had really said.

A line `to interpreter` that `ends` the night has `marks last_word`, so that nothing is
seen after the answer but the ending.

## Style

- Short, specific, human. One thought to a piece, and rarely more than 14 words.
- No dashes, no speeches, no threats from films, nothing explained twice.
- Haskan is clipped: short sentences, facts, few adjectives. Veluan is looser: he
  circles, remembers objects and weather, answers beside the question.
- An `alt:` is a temptation. It should be useful to somebody, or funny, and it
  should cost something later.
- Use names on purpose. A name is the hardest thing in the room to lie about.
