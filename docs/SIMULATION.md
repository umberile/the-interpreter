# How the room thinks

The simulation is a plain library (`crates/sim`). It has no window, no clock, no
floating point and no randomness: a night is a pure function of the written
content and the list of choices the player made.

## Vocabulary

| Word | Meaning |
|---|---|
| **Entity** | A person, place, thing or time. Has a display name. If the name is *proper* it is heard by everyone (rule 1). |
| **Slot** | A question that has an answer: `where(ilo, ninth)`. A relation applied to its arguments. |
| **Claim** | A slot with a value: `where(ilo, ninth) = landing`, or `not where(ilo, ninth) = landing`. |
| **Relation** | `one` (a slot has a single true value, so two different values clash) or `many` (values pile up, and only a `not` clashes). |
| **Value tree** | `landing < riverbank < marrel`. A vaguer value never clashes with a sharper one inside it. This is why softening is safer than inventing. |
| **Rule** | `if where(?p, ninth) = boat then knows(?p, sinking) = yes`. Derived beliefs remember what they were derived from. |
| **Moment** | One thing that happened in the room, numbered, with the time on the wall clock. Every belief, doubt, feeling and accusation points back at moments. |

## A line

A line is written by hand in short pieces. Each piece has to make sense alone, so
any of them can be dropped. Speech is first person both ways, as working
interpreters do it: the prisoner says "I was at the landing" and you say "I was
at the landing".

Each piece carries data:

- `claim C`: the speaker asserts it. `maybe C`: asserts it without being sure.
- `ask S`: the speaker wants that slot answered.
- `said WHO C`: "you told me that C". The person it is about can tell if they never did.
- `act A`: a move that is not a fact: `threat`, `offer`, `thanks`, `insult`, `refuse`, `plead`, `coach`, `warn`.
- `tone T`: plain, gentle, cold, hard, pleading, bitter, warm, afraid, mocking, formal.
- `show S`: what anyone can see while it is said: weeping, laughing, nodding, shaking the head, trembling, anger, pointing.

For each piece the player says it as it is, softens it, sharpens it, leaves it
out, or uses one of the written alternatives. A line may also have an *opening*:
a piece with no original, where the player can add something nobody said.

## What the listener does with it

The listener never sees the original. They get what a person in the chair would get:

1. **Names.** Every proper name in the original *and* in the translation. A name
   that was said but not accounted for is a loose name. A name you used that the
   speaker never said is an added name. The speaker listens for this too.
2. **Length.** How long the original took against how long you took.
3. **What it looked like.** Tears, laughter, a shaken head, set against the tone
   and meaning of what you said.
4. **The words.** Each claim is remembered twice: that the speaker *said* it, and,
   as far as the listener trusts them, that it is *so*.
5. **Whether it answered the question.** The question they *asked*, which is not
   always the question you passed on.

Then every new belief is compared with every old one. A clash makes a `Conflict`
holding both sides and the moments they came from.

The listener's line of reply is chosen from *what they heard*, never from what was meant.

## Doubt

A doubt has a cause (one or more moments), a kind, a weight and someone it is
about. There is no meter: the total is only used to choose behaviour, and the
game can always list the causes. An accusation is only possible when it can name
at least two things that conflicted, and the game shows both.

## Choosing what is said next

A written line has conditions (what the speaker must believe, feel or remember)
and the wants it serves. Among the lines whose conditions hold, the one that
serves the strongest want is said. Ties go to the more specific line, then to
the order in the file. Generic lines exist for every situation, so an unplanned
lie always gets an answer. They can quote the exact words that clashed.

## Between nights

What was said while the recorder's light was on is compared, piece by piece, by a
second interpreter, whose report is evidence like any other. The choices, the
beliefs and the tape all go into the save.
