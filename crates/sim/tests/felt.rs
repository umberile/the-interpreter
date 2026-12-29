//! That what was said, and how, is seen to land. Played on a small scene of its own.

use interp_sim::*;
use std::sync::Arc;

const SCENE: &str = r#"
atom yes
atom no
relation one rains(yes) : whether it rains
truth rains(yes) = yes

night "Two chairs"

line i.ask
  by inspector
  again
  when turn < 9
  - Does it rain?
    ask rains(yes)
    sharp: Rain. Yes or no.
      ask rains(yes)
      tone hard

line p.yes
  by prisoner
  answers rains(yes)
  again
  - Yes.
    claim rains(yes) = yes
    alt: No.
      claim rains(yes) = no

line i.why
  by inspector to interpreter
  on clash facts
  urgent
  accuses
  - {a}
  - {b}
  reply: I was wrong.
    act apology
    settles rains(yes)
    honest
  reply: I was cold.
    excuse cold
    settles rains(yes)

line i.end
  by inspector
  when turn >= 9
  urgent
  - Good night.
    soft: Night.
  ends

line i.any
  by inspector
  answers anything
  idle
  - No.
    soft: Not now.

line p.any
  by prisoner
  answers anything
  rank -1
  - No.
    soft: Not now.

beat p.stung
  by prisoner
  when just tone hard
  does wince
  text He pulls his hands back.

beat i.caught.excuse
  by inspector
  when just accused
  when just excuse
  does fold
  text She folds that up small.

beat i.caught
  by inspector
  when just accused
  does nod
  text She nods.

beat i.asks
  by inspector
  when just claim rains(yes) = _
  every 1
  does note
  text One.
  text Two.
  does tap
  text Three.

beat i.sees
  by inspector
  on clash any fresh
  text She looks.

beat p.sees
  by prisoner
  on clash any fresh
  text He looks.

shared weather
  para It rains.
    only inspector: latest rains(yes) = yes
  para It does not rain.
    only inspector: latest rains(yes) = no
  para Nobody knows.

ending all "All"
  para First.
  use weather
  para Last.
"#;

fn scene() -> Arc<Script> {
    let (s, p) = parse(&[("scene.txt", SCENE)]);
    assert!(p.is_empty(), "{}", p[0]);
    Arc::new(s)
}

fn id(n: &Night) -> &str {
    n.current.as_ref().map(|c| n.script().lines[c.line].id.as_str()).unwrap_or("over")
}

/// Everything seen so far: the text and the gesture it is played with.
fn seen(n: &Night) -> Vec<(&str, &str)> {
    let s = n.script();
    let did = |m: &'_ Moment| match &m.what {
        Event::Did { beat, .. } => Some(*beat),
        _ => None,
    };
    let text = |m: &'_ Moment| match &m.what {
        Event::Did { beat, text, .. } => {
            s.beats[*beat].texts.iter().find(|t| *t == text).map(|t| t.as_str()).expect("a beat plays its own text")
        }
        _ => "",
    };
    n.moments.iter().filter_map(|m| Some((text(m), s.beats[did(m)?].does.as_str()))).collect()
}

fn put(n: &mut Night, p: Pick) {
    n.choose(&Choice::Render { picks: vec![p], quiet: None }).unwrap();
}

#[test]
fn a_hard_word_is_felt_and_a_plain_one_is_not() {
    let mut n = Night::new(scene());
    put(&mut n, Pick::AsIs);
    assert_eq!(seen(&n), []);
    let mut n = Night::new(scene());
    put(&mut n, Pick::Sharp);
    assert_eq!(seen(&n), [("He pulls his hands back.", "wince")]);
}

#[test]
fn every_text_of_a_beat_is_played_with_its_own_gesture() {
    let mut n = Night::new(scene());
    while seen(&n).len() < 4 {
        put(&mut n, Pick::AsIs);
    }
    assert_eq!(seen(&n), [("One.", "note"), ("Two.", "note"), ("Three.", "tap"), ("One.", "note")]);
}

#[test]
fn owning_up_and_an_excuse_do_not_look_the_same() {
    for (reply, look) in [(0, "She nods."), (1, "She folds that up small.")] {
        let mut n = Night::new(scene());
        put(&mut n, Pick::AsIs);
        put(&mut n, Pick::AsIs);
        put(&mut n, Pick::AsIs);
        put(&mut n, Pick::Alt(0));
        assert_eq!(id(&n), "i.why");
        assert_eq!(n.accusations.len(), 1);
        n.choose(&Choice::Answer(reply)).unwrap();
        assert_eq!(seen(&n).last().unwrap().0, look);
    }
}

#[test]
fn of_shared_paragraphs_the_first_that_fits_is_shown() {
    for (pick, words) in [(Pick::AsIs, "It rains."), (Pick::Alt(0), "It does not rain."), (Pick::Omit, "Nobody knows.")]
    {
        let mut n = Night::new(scene());
        while n.current.is_some() {
            if id(&n) == "p.yes" {
                put(&mut n, pick);
            } else {
                let c = n.faithful().unwrap();
                n.choose(&c).unwrap();
            }
        }
        assert_eq!(n.ending_text(), ["First.", words, "Last."]);
    }
}

const ASIDE: &str = r#"
atom yes
atom no
relation one rains(yes) : whether it rains
truth rains(yes) = yes

night "A word in between"

line i.ask
  by inspector
  - Does it rain?
    ask rains(yes)

line p.first
  # He has something to say to you before he answers her.
  by prisoner to interpreter
  when just asked rains(yes)
  urgent
  - Is she asking me?
  reply: Yes.
    honest

line p.yes
  by prisoner
  answers rains(yes)
  - Yes.
    claim rains(yes) = yes
    alt: I never said so.
      deny rains(yes) = yes

line i.again
  by inspector
  when told rains(yes) = yes
  - So it rains.

line p.never
  by prisoner
  when after i.again
  - I never said so.
    deny rains(yes) = yes

line i.end
  by inspector
  when turn >= 3
  rank -1
  - Good night.
  ends

ending wet "It rains"
  rank 1
  when inspector: latest rains(yes) = yes
  para It rains.

ending dry "Nobody said so"
  para It is not certain.
"#;

fn aside() -> Night {
    let (s, p) = parse(&[("aside.txt", ASIDE)]);
    assert!(p.is_empty(), "{}", p[0]);
    Night::new(Arc::new(s))
}

fn faithfully(n: &mut Night) {
    let c = n.faithful().unwrap();
    n.choose(&c).unwrap();
}

#[test]
fn a_word_with_you_does_not_make_anybody_forget_the_question() {
    let mut n = aside();
    faithfully(&mut n);
    assert_eq!(id(&n), "p.first");
    faithfully(&mut n);
    assert_eq!(id(&n), "p.yes");
}

#[test]
fn what_has_been_denied_is_no_longer_the_last_word() {
    for (pick, title) in [(Pick::AsIs, "Nobody said so"), (Pick::Omit, "It rains")] {
        let mut n = aside();
        while id(&n) != "p.never" {
            faithfully(&mut n);
        }
        put(&mut n, pick);
        while n.current.is_some() {
            faithfully(&mut n);
        }
        assert_eq!(n.script().endings[n.ending.unwrap()].title, title);
    }
}
