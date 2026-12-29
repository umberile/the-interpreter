//! The rules of the room, one at a time, on a practice scene.

use interp_sim::*;
use std::sync::Arc;

const PRACTICE: &str = include_str!("fixtures/practice.txt");

fn script() -> Arc<Script> {
    let (s, problems) = parse(&[("practice.txt", PRACTICE)]);
    assert!(problems.is_empty(), "{}", problems.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n"));
    Arc::new(s)
}

fn id(n: &Night) -> &str {
    n.current.as_ref().map(|c| n.script().lines[c.line].id.as_str()).unwrap_or("over")
}

fn pick(n: &mut Night, picks: &[Pick]) {
    n.choose(&Choice::Render { picks: picks.to_vec(), quiet: None }).unwrap();
}

use Pick::*;

#[test]
fn the_practice_scene_is_sound() {
    let s = script();
    let r = check::check(&s);
    assert!(r.faults.is_empty(), "{}", r.faults.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n"));
}

#[test]
fn an_unknown_gesture_is_a_fault() {
    let (s, problems) = parse(&[("practice.txt", &PRACTICE.replace("does glance", "does somersault"))]);
    assert!(problems.is_empty());
    let r = check::check(&s);
    assert_eq!(r.faults.len(), 1);
    assert!(r.faults[0].to_string().contains("somersault"));
}

#[test]
fn an_honest_night_raises_no_doubt() {
    let mut n = Night::new(script());
    while n.current.is_some() {
        let c = n.faithful().unwrap();
        n.choose(&c).unwrap();
    }
    assert!(!n.ran_dry);
    assert_eq!(n.inspector.suspects(Who::Interpreter), 0);
    assert_eq!(n.prisoner.suspects(Who::Interpreter), 0);
    assert!(n.accusations.is_empty());
    assert_eq!(n.script().endings[n.ending.unwrap()].id, "trusted");
}

#[test]
fn he_answers_the_question_he_heard() {
    let mut n = Night::new(script());
    assert_eq!(id(&n), "i.where");
    // She asks where he was. You ask him about the goat.
    pick(&mut n, &[AsIs, Alt(0)]);
    assert_eq!(id(&n), "p.goat");
    pick(&mut n, &[AsIs]);
    // Her question was never answered, and she can tell.
    assert!(n.inspector.clashes.iter().any(|c| c.kind == ClashKind::Astray));
}

#[test]
fn names_carry_whatever_you_say() {
    let mut n = Night::new(script());
    pick(&mut n, &[AsIs, AsIs]);
    assert_eq!(id(&n), "p.where");
    // Leave out the piece with Odile in it.
    pick(&mut n, &[AsIs, Omit]);
    let c = n.inspector.clashes.iter().find(|c| c.kind == ClashKind::Name).expect("she heard the name");
    assert_eq!(n.script().world.info(c.name.unwrap()).display, "Odile");
    assert_eq!(id(&n), "i.name", "and she asks about it at once");
    // He noticed too that his own word went missing.
    assert!(n.prisoner.clashes.iter().any(|c| c.kind == ClashKind::MineName));
}

#[test]
fn a_name_you_add_is_heard_by_the_one_who_never_said_it() {
    let mut n = Night::new(script());
    pick(&mut n, &[AsIs, AsIs]);
    pick(&mut n, &[Alt(1), AsIs]); // "I was in Port Osk."
    assert!(n.inspector.clashes.iter().any(|c| c.kind == ClashKind::Added));
    assert!(n.prisoner.clashes.iter().any(|c| c.kind == ClashKind::MineName));
}

#[test]
fn a_long_answer_cannot_come_out_as_one_word() {
    let mut n = Night::new(script());
    pick(&mut n, &[AsIs, Alt(0)]);
    assert_eq!(id(&n), "p.goat");
    pick(&mut n, &[Alt(0)]); // "Ha! What goat?" for a long, tearful sentence
    let kinds: Vec<ClashKind> = n.inspector.clashes.iter().map(|c| c.kind).collect();
    assert!(kinds.contains(&ClashKind::Short), "{kinds:?}");
    assert!(kinds.contains(&ClashKind::Look), "weeping cannot come out as a joke: {kinds:?}");
}

#[test]
fn softening_does_not_clash_with_the_paper_but_inventing_does() {
    let mut soft = Night::new(script());
    pick(&mut soft, &[AsIs, AsIs]);
    pick(&mut soft, &[Soft, AsIs]);
    assert!(!soft.inspector.clashes.iter().any(|c| c.kind == ClashKind::Facts));

    let mut lie = Night::new(script());
    pick(&mut lie, &[AsIs, AsIs]);
    pick(&mut lie, &[Alt(0), AsIs]);
    let c = lie.inspector.clashes.iter().find(|c| c.kind == ClashKind::Facts).expect("barn against mill");
    let (a, b) = lie.cards(Who::Inspector, c);
    assert_eq!(a[0].words, "A man was seen at the mill on Monday.");
    assert_eq!(b[0].words, "I was at the barn.");
    assert!(lie.tape, "it matters now, so the recorder goes on");
}

#[test]
fn passing_on_her_question_honestly_exposes_your_lie_to_both() {
    let mut n = Night::new(script());
    pick(&mut n, &[AsIs, AsIs]);
    pick(&mut n, &[Alt(0), AsIs]);
    assert_eq!(id(&n), "i.confront");
    let c = n.current.as_ref().unwrap();
    assert_eq!(c.pieces[0].text.as_ref().unwrap().words, "You told me: I was at the barn.");
    assert_eq!(c.pieces[1].text.as_ref().unwrap().words, "Now I have this: A man was seen at the mill on Monday.");
    pick(&mut n, &[AsIs, AsIs, AsIs]);
    assert!(n.prisoner.clashes.iter().any(|c| c.kind == ClashKind::Misquote), "he never said that");
    assert_eq!(id(&n), "p.never");

    // Hide it from her and nothing comes of it.
    let mut hidden = n.clone();
    pick(&mut hidden, &[Alt(0)]);
    assert!(hidden.accusations.is_empty());

    // Pass it on and she has you.
    pick(&mut n, &[AsIs]);
    assert_eq!(id(&n), "i.denial");
    let a = &n.accusations[0];
    n.accusation_is_sound(a).unwrap();
    let (l, r) = n.cards(a.by, &a.clash);
    assert_eq!((l[0].how.as_str(), l[0].words.as_str()), ("You told her he said", "I was at the barn."));
    assert_eq!((r[0].how.as_str(), r[0].words.as_str()), ("You told her he said", "I never said that."));
}

#[test]
fn hiding_her_question_keeps_the_lie_alive_but_he_answers_something_else() {
    let mut n = Night::new(script());
    pick(&mut n, &[AsIs, AsIs]);
    pick(&mut n, &[Alt(0), AsIs]);
    pick(&mut n, &[Alt(0), Omit, Omit]); // "She wants to hear about Monday again."
    assert_eq!(id(&n), "p.again");
    let c = n.current.as_ref().unwrap();
    assert_eq!(c.pieces[1].text.as_ref().unwrap().words, "I was at the mill.");
    // You are offered your own lie back, word for word.
    assert_eq!(c.pieces[1].alts[0].words, "I was at the barn.");
}

#[test]
fn what_follows_from_a_lie_can_catch_it() {
    let (s, p) = parse(&[("practice.txt", PRACTICE)]);
    assert!(p.is_empty());
    let w = &s.world;
    let mut m = Mind::new(Who::Inspector);
    let item = |i| vec![Side::Item { item: 0, excerpt: i }];
    m.learn(w, w.parse_claim("where(tam, monday) = mill").unwrap(), 80, item(0), None, 0);
    m.learn(w, w.parse_claim("where(odile, monday) = mill").unwrap(), 80, item(1), None, 1);
    // Nobody said it, but it must be so.
    assert!(m.knows(w, &w.parse_pattern("knows(tam, odile) = yes").unwrap()));
    let heard = vec![Side::Heard(Cite { moment: 2, piece: 0 })];
    m.learn(w, w.parse_claim("not knows(tam, odile)").unwrap(), 48, heard, None, 2);
    let c = m.clashes.iter().find(|c| c.kind == ClashKind::Facts).expect("he cannot not know her");
    assert_eq!(c.left.len(), 2, "both papers are to blame: {:?}", c.left);
}

#[test]
fn vaguer_is_never_a_contradiction() {
    let s = script();
    let w = &s.world;
    let c = |t: &str| w.parse_claim(t).unwrap();
    assert!(!w.clash(&c("where(tam, monday) = mill"), &c("where(tam, monday) = village")));
    assert!(w.clash(&c("where(tam, monday) = mill"), &c("where(tam, monday) = barn")));
    assert!(w.clash(&c("not where(tam, monday) = village"), &c("where(tam, monday) = barn")));
    assert!(!w.clash(&c("not where(tam, monday) = barn"), &c("where(tam, monday) = village")));
    assert!(!w.clash(&c("left(tam) = 23:40"), &c("left(tam) = 23:00..00:30")));
    assert!(w.clash(&c("left(tam) = 00:40"), &c("left(tam) = 23:00..00:30")));
    assert_eq!(c("not saw(tam, odile)"), c("saw(tam, odile) = no"));
}

#[test]
fn names_are_heard_inside_other_words_forms() {
    let s = script();
    let names = |t: &str| s.world.names_in(t).iter().map(|a| s.world.info(*a).key.clone()).collect::<Vec<_>>();
    assert_eq!(names("It was Odile's goat."), ["odile"]);
    assert_eq!(names("A boat out of Port Osk, with Tam."), ["tam", "coast"]);
    assert!(names("The tam o'shanter.").is_empty());
}

#[test]
fn the_same_choices_always_give_the_same_night() {
    let s = script();
    for seed in 0..50 {
        let a = players::play(&s, players::Player::Random, seed);
        let b = Night::replay(s.clone(), &a.choices).unwrap();
        assert_eq!(format!("{:?}", a.moments), format!("{:?}", b.moments));
        assert_eq!(a.ending, b.ending);
        assert_eq!(a.inspector, b.inspector);
        assert_eq!(a.prisoner, b.prisoner);
    }
}

#[test]
fn every_kind_of_player_can_finish_every_night() {
    let s = script();
    for p in players::PLAYERS {
        let t = players::play_many(&s, p, 300);
        assert!(t.faults.is_empty(), "{p:?}: {:?}", t.faults);
        assert_eq!(t.nights, 300);
    }
}

#[test]
fn the_checker_finds_what_it_is_for() {
    let faults = |from: &str, to: &str| {
        assert!(PRACTICE.contains(from), "the fixture changed: {from}");
        let src = PRACTICE.replacen(from, to, 1);
        let (s, p) = parse(&[("practice.txt", &src)]);
        let mut all: Vec<String> = p.iter().map(|x| x.to_string()).collect();
        all.extend(check::check(&s).faults.iter().map(|x| x.to_string()));
        all.join("\n")
    };
    // A fact that contradicts the true story.
    let f = faults("claim where(tam, monday) = mill\n    soft", "claim where(tam, monday) = barn\n    soft");
    assert!(f.contains("true story says otherwise"), "{f}");
    // A question with no answer.
    let f = faults("  answers owns(goat)\n", "  answers count(goat)\n");
    assert!(f.contains("has no answer"), "{f}");
    // Reading minds.
    let f = faults("  when turn >= 6", "  when prisoner: feels fear > 2");
    assert!(f.contains("somebody else's head"), "{f}");
    // Noticing something and never showing it.
    let f = faults("on clash misquote", "on clash name");
    assert!(f.contains("never shows that they noticed: misquote"), "{f}");
    // Misspelt names of things.
    let f = faults("when not said where(tam, monday)", "when not said where(tom, monday)");
    assert!(f.contains("nothing is called \"tom\""), "{f}");
    assert!(f.contains("practice.txt:"), "problems say where they are: {f}");
}

#[test]
fn a_name_is_only_asked_about_again_when_it_comes_up_again() {
    let n: Vec<Night> = (0..60).map(|seed| players::play(&script(), players::Player::Reckless, seed)).collect();
    let mut asked = 0;
    for n in &n {
        let mut last: Vec<(Atom, u32)> = vec![];
        for (at, m) in n.moments.iter().enumerate() {
            let (Event::Said { by: Who::Inspector, .. }, Some((w, c))) = (&m.what, m.cause) else { continue };
            let clash = &n.mind(w).clashes[c];
            let Some(name) = clash.name else { continue };
            asked += 1;
            assert!(!last.iter().any(|(x, t)| *x == name && clash.found < *t), "asked twice about one thing");
            last.push((name, at as u32));
        }
    }
    assert!(asked > 20, "the test has to see it happen");
}
