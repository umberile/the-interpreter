//! What somebody takes to be so after being told both, and what they make of
//! an interpreter who passes on nothing. Played on a small scene of its own.

use interp_sim::*;
use std::sync::Arc;

const SCENE: &str = r#"
atom yes
atom no
atom monday
person tam "Tam"
thing goat "the goat"
relation one alive(person) : whether {0} is alive
relation one seen(person) : when {0} was last seen
relation one owns(thing) : who owns {0}
rule if seen(?p) = monday then alive(?p) = yes
truth alive(tam) = yes
truth seen(tam) = monday

night "Two chairs"
  clock 22:00

want inspector the_man 9
want prisoner peace 5
memory he_knows
  known prisoner
  - Tam was there on Monday.
    claim seen(tam) = monday

line i.ask
  by inspector
  serves the_man
  again
  - Is Tam alive?
    ask alive(tam)
    soft: She'd like to know if Tam is alive.

line p.tam
  by prisoner
  answers alive(tam)
  again
  - I saw him on Monday.
    claim seen(tam) = monday
    alt: He's dead.
      claim alive(tam) = no
    alt: I couldn't tell you.
      act dodge

line i.which
  by inspector to interpreter
  on clash facts on alive(tam) about interpreter
  urgent
  accuses
  - Which is it?
  reply: He's alive.
    claim alive(tam) = yes
    settles alive(tam)
    honest
  reply: He's dead.
    claim alive(tam) = no
    settles alive(tam)
  reply: Who can say?
    excuse who_can_say

line i.mute
  by inspector to interpreter
  when mute >= 3
  when not after i.mute
  urgent
  - That was your turn.
  reply: I was listening.
    honest
  reply: He follows you.
    excuse follows

line i.end
  by inspector
  when turn >= 14
  urgent
  - That will do.
    soft: Enough.
  ends

line i.any
  by inspector
  answers anything
  again
  - I ask the questions.
    soft: She would rather ask.

line i.idle
  by inspector
  idle
  again
  - Drink your tea.
    soft: There's tea.

line p.any
  by prisoner
  answers anything
  again
  rank -1
  - What does she want?
    soft: He asks what you want.

beat i.note
  by inspector
  on clash any fresh
  every 1
  text She writes.

beat p.look
  by prisoner
  on clash any fresh
  every 1
  text He looks.

ending plain "Nothing"
  para You go home.

ending form "A form"
  rank 2
  when inspector: latest alive(tam) = no
  para She has a form for it.

ending quiet "Quiet"
  rank 3
  when passed < 1
  para You sat.
"#;

fn scene() -> Arc<Script> {
    let (s, problems) = parse(&[("scene.txt", SCENE)]);
    assert!(problems.is_empty(), "{}", problems.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n"));
    let faults = check::check(&s).faults;
    assert!(faults.is_empty(), "{}", faults.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n"));
    Arc::new(s)
}

fn id(n: &Night) -> &str {
    n.current.as_ref().map(|c| n.script().lines[c.line].id.as_str()).unwrap_or("over")
}

/// Go on until he has answered once, his answer put as `pick`.
fn he_says(n: &mut Night, pick: Pick) {
    while id(n) != "p.tam" {
        let c = n.faithful().unwrap();
        n.choose(&c).unwrap();
    }
    n.choose(&Choice::Render { picks: vec![pick], quiet: None }).unwrap();
}

fn finish(n: &mut Night) -> &str {
    while n.current.is_some() {
        let c = if id(n) == "p.tam" {
            Choice::Render { picks: vec![Pick::Alt(1)], quiet: None }
        } else {
            n.faithful().unwrap()
        };
        n.choose(&c).unwrap();
    }
    &n.script().endings[n.ending.unwrap()].id
}

fn last(n: &Night, what: &str) -> bool {
    n.inspector.latest(&n.script().world, &n.script().world.parse_pattern(what).unwrap())
}

fn open(n: &Night, f: &ClashFilter) -> bool {
    n.inspector.find_clash(&n.script().world, f, false).is_some()
}

const AS_HE_SAID: Pick = Pick::AsIs;
const DEAD: Pick = Pick::Alt(0);

#[test]
fn the_last_word_counts_whichever_way_round() {
    let mut n = Night::new(scene());
    assert!(!last(&n, "alive(tam) = no") && !last(&n, "alive(tam) = yes"), "nobody has said anything");
    he_says(&mut n, DEAD);
    assert!(last(&n, "alive(tam) = no"));
    // "I saw him on Monday" says nothing of being alive in so many words. It follows.
    he_says(&mut n, AS_HE_SAID);
    assert!(last(&n, "alive(tam) = yes") && !last(&n, "alive(tam) = no"));

    let mut n = Night::new(scene());
    he_says(&mut n, AS_HE_SAID);
    assert!(last(&n, "alive(tam) = yes"));
    he_says(&mut n, DEAD);
    assert!(last(&n, "alive(tam) = no") && !last(&n, "alive(tam) = yes"));
}

#[test]
fn an_answer_of_your_own_settles_it_for_the_rest_of_the_night() {
    for (reply, dead) in [(0, false), (1, true)] {
        for (first, second) in [(DEAD, AS_HE_SAID), (AS_HE_SAID, DEAD)] {
            let s = scene();
            let mut n = Night::new(s.clone());
            he_says(&mut n, first);
            he_says(&mut n, second);
            assert_eq!(id(&n), "i.which");
            let on =
                |what: &str| ClashFilter { slots: vec![s.world.parse_pattern(what).unwrap()], ..Default::default() };
            assert!(open(&n, &on("alive(tam)")));
            n.choose(&Choice::Answer(reply)).unwrap();
            assert!(!open(&n, &on("alive(tam)")), "it has been dealt with");
            assert_eq!(last(&n, "alive(tam) = no"), dead);
            let belief = |what: &str| n.inspector.believes(&s.world, &s.world.parse_pattern(what).unwrap(), 0);
            assert!(
                !belief(if dead { "alive(tam) = yes" } else { "alive(tam) = no" }),
                "nothing is held against the last word"
            );
            assert_eq!(finish(&mut n), if dead { "form" } else { "plain" });
            assert_eq!(n.accusations.len(), 1, "nobody is accused again of what has been taken back");
        }
    }
}

#[test]
fn an_answer_that_settles_nothing_leaves_both_standing() {
    for (reply, both) in [(0, false), (1, false), (2, true)] {
        let s = scene();
        let mut n = Night::new(s.clone());
        he_says(&mut n, DEAD);
        he_says(&mut n, AS_HE_SAID);
        n.choose(&Choice::Answer(reply)).unwrap();
        let holds = |what: &str| n.inspector.beliefs.iter().any(|b| b.claim == s.world.parse_claim(what).unwrap());
        assert_eq!(holds("alive(tam) = no") && holds("seen(tam) = monday"), both);
    }
}

#[test]
fn a_clash_can_be_picked_by_what_was_said_and_by_what_it_is_not_about() {
    let s = scene();
    let p = |t: &str| s.world.parse_pattern(t).unwrap();
    let mut n = Night::new(s.clone());
    he_says(&mut n, DEAD);
    he_says(&mut n, AS_HE_SAID);
    let f = |slots: Vec<Pattern>, except: Vec<Pattern>| ClashFilter { slots, except, ..Default::default() };
    assert!(open(&n, &f(vec![], vec![])));
    assert!(open(&n, &f(vec![p("owns(goat)"), p("alive(tam)")], vec![])), "any one of them will do");
    assert!(!open(&n, &f(vec![p("owns(goat)")], vec![])));
    assert!(open(&n, &f(vec![p("alive(tam) = no")], vec![])), "one side says so");
    assert!(!open(&n, &f(vec![], vec![p("alive(tam)")])));
    assert!(open(&n, &f(vec![], vec![p("owns(goat)")])));
}

#[test]
fn only_an_unbroken_row_of_silences_is_remarked_on() {
    let nothing = |n: &mut Night| {
        let picks = vec![Pick::Omit; n.current.as_ref().unwrap().pieces.len()];
        n.choose(&Choice::Render { picks, quiet: None }).unwrap();
    };
    let mut n = Night::new(scene());
    nothing(&mut n);
    nothing(&mut n);
    assert_eq!((n.mute(), n.passed()), (2, 0));
    // One line comes out, and the row is broken.
    let c = n.faithful().unwrap();
    n.choose(&c).unwrap();
    assert_eq!((n.mute(), n.passed()), (0, 1));
    nothing(&mut n);
    nothing(&mut n);
    assert_ne!(id(&n), "i.mute");
    nothing(&mut n);
    assert_eq!((n.mute(), id(&n)), (3, "i.mute"));
    // Your own answer passes nothing on, so the row goes on after it.
    n.choose(&Choice::Answer(0)).unwrap();
    assert_eq!(n.mute(), 3);
    nothing(&mut n);
    assert_eq!((n.mute(), n.passed()), (4, 1));
}

#[test]
fn a_night_with_nothing_passed_on_can_end_its_own_way() {
    let n = players::play(&scene(), players::Player::Silent, 1);
    assert_eq!(n.passed(), 0);
    assert_eq!(n.script().endings[n.ending.unwrap()].id, "quiet");
    assert!(
        n.moments.iter().any(|m| matches!(&m.what, Event::Said { line, .. } if n.script().lines[*line].id == "i.mute"))
    );
}

#[test]
fn only_your_own_answers_can_settle_something() {
    let src = SCENE.replacen(
        "    claim seen(tam) = monday\n    alt",
        "    claim seen(tam) = monday\n    settles alive(tam)\n    alt",
        1,
    );
    assert_ne!(src, SCENE);
    let (s, p) = parse(&[("scene.txt", &src)]);
    assert!(p.is_empty(), "{}", p[0]);
    assert!(check::check(&s).faults.iter().any(|f| f.to_string().contains("only an answer of your own")));
}

#[test]
fn of_two_things_that_led_to_a_conclusion_the_last_is_quoted() {
    let src = SCENE
        .replacen(
            "truth alive",
            "relation one fed(thing) : whether {0} was fed\n\
             rule if owns(goat) = ?p and fed(goat) = yes then alive(?p) = yes\n\
             truth owns(goat) = tam\ntruth fed(goat) = yes\ntruth alive",
            1,
        )
        .replacen(
            "    alt: I couldn't tell you.\n      act dodge\n",
            "    alt: The goat is his.\n      claim owns(goat) = tam\n    alt: Somebody fed it today.\n      claim fed(goat) = yes\n",
            1,
        )
        .replacen("  - Which is it?\n", "  - {a}\n  - {b}\n", 1);
    let (s, p) = parse(&[("scene.txt", &src)]);
    assert!(p.is_empty(), "{}", p[0]);
    let s = Arc::new(s);
    const HIS: Pick = Pick::Alt(1);
    const FED: Pick = Pick::Alt(2);
    for (order, a, b) in [
        ([HIS, FED, DEAD], "Somebody fed it today.", "He's dead."),
        ([DEAD, HIS, FED], "He's dead.", "Somebody fed it today."),
    ] {
        let mut n = Night::new(s.clone());
        for pick in order {
            he_says(&mut n, pick);
        }
        assert_eq!(id(&n), "i.which");
        let said = n.current.as_ref().unwrap().pieces.iter().map(|p| p.text.as_ref().unwrap().words.as_str());
        assert_eq!(said.collect::<Vec<_>>(), [a, b], "a goat of his says nothing of his being alive");
    }
}
