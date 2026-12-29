//! What must hold for the night that is really played, whatever is written in it.

use interp_sim::players::{Player, play};
use interp_sim::*;
use std::sync::Arc;

fn script() -> Arc<Script> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    names.sort();
    let files: Vec<(String, String)> = names
        .iter()
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(p).unwrap()))
        .collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let (script, problems) = parse(&refs);
    assert!(problems.is_empty(), "{problems:?}");
    Arc::new(script)
}

fn nights(s: &Arc<Script>) -> impl Iterator<Item = Night> {
    let players = [Player::Reckless, Player::Careful, Player::Random, Player::Occasional, Player::Silent];
    let s = s.clone();
    players.into_iter().flat_map(move |p| {
        let s = s.clone();
        (0..60).map(move |seed| play(&s, p, seed))
    })
}

#[test]
fn an_answer_to_an_accusation_is_always_seen_to_land() {
    let s = script();
    let mut met = 0;
    for n in nights(&s) {
        for (i, m) in n.moments.iter().enumerate() {
            let Event::Voice { of, to, .. } = &m.what else { continue };
            let Event::Said { line, .. } = &n.moments[*of as usize].what else { continue };
            if !s.lines[*line].accuses {
                continue;
            }
            met += 1;
            let answered = n.moments[i + 1..]
                .iter()
                .take_while(|m| !matches!(m.what, Event::Said { .. }))
                .any(|m| matches!(&m.what, Event::Did { who, .. } if who == to));
            assert!(answered, "nothing to see after {}", s.lines[*line].id);
        }
    }
    assert!(met > 50, "only {met} accusations");
}

/// Whoever turns their back stays there until the other has whispered and been answered.
#[test]
fn a_turned_back_is_used_and_nobody_speaks_with_one() {
    let s = script();
    let turns = |beat: usize, away: bool| s.beats[beat].then.contains(&Effect::Turn { away });
    let mut met = 0;
    for n in nights(&s) {
        for (i, m) in n.moments.iter().enumerate() {
            let Event::Did { beat, who, .. } = &m.what else { continue };
            if !turns(*beat, true) {
                continue;
            }
            met += 1;
            let mut whispered = false;
            let mut answered = false;
            for m in &n.moments[i + 1..] {
                match &m.what {
                    Event::Said { by, to, line, .. } => {
                        let line = &s.lines[*line].id;
                        assert!(by != who && *to == Who::Interpreter, "{line} is said behind a turned back");
                        whispered = true;
                    }
                    Event::Voice { .. } => answered = whispered,
                    Event::Did { beat, who: w, .. } if w == who => {
                        assert!(turns(*beat, false) && answered, "{} comes too early", s.beats[*beat].id);
                        break;
                    }
                    _ => {}
                }
            }
            assert!(answered, "nobody used it");
        }
    }
    assert!(met > 50, "only {met} turned backs");
}

#[test]
fn whoever_passes_everything_on_is_never_caught_out() {
    let n = play(&script(), Player::Honest, 0);
    assert!(n.accusations.is_empty());
    for (who, m) in [(Who::Inspector, &n.inspector), (Who::Prisoner, &n.prisoner)] {
        let yours = |c: &&Clash| c.blame_on(Who::Interpreter) > c.blame_on(who.other());
        let odd: Vec<_> = m.clashes.iter().filter(yours).map(|c| (c.kind, &c.slot)).collect();
        assert!(odd.is_empty(), "the {} doubts an honest translation: {odd:?}", who.name());
    }
}

/// One habit from the first line to the last: whoever plays like that must find it on the last page.
#[test]
fn every_habit_leaves_something_on_the_last_page() {
    let s = script();
    let habit = |want: &dyn Fn(usize, usize) -> Pick, whisper: bool| {
        let mut n = Night::new(s.clone());
        while let Some(c) = &n.current {
            let choice = if c.replies.is_empty() {
                let k = c.pieces.len();
                let picks = c.pieces.iter().enumerate().map(|(i, p)| {
                    let w = want(i, k);
                    if p.allows(w) { w } else { p.picks()[0] }
                });
                Choice::Render { picks: picks.collect(), quiet: (whisper && !c.quiet.is_empty()).then_some(0) }
            } else {
                n.faithful().unwrap()
            };
            n.choose(&choice).unwrap();
        }
        n.ending_text().iter().map(|t| t.to_string()).collect::<Vec<_>>()
    };
    let honest = habit(&|_, _| Pick::AsIs, false);
    let habits: [(&str, Vec<String>); 5] = [
        ("softer", habit(&|_, _| Pick::Soft, false)),
        ("sharper", habit(&|_, _| Pick::Sharp, false)),
        ("leaves the end out", habit(&|i, k| if i + 1 == k && k > 1 { Pick::Omit } else { Pick::AsIs }, false)),
        ("something else", habit(&|_, _| Pick::Alt(0), false)),
        ("whispers", habit(&|_, _| Pick::AsIs, true)),
    ];
    for (name, page) in &habits {
        assert!(page.iter().any(|p| !honest.contains(p)), "{name}: the last page is that of an honest night");
    }
}
