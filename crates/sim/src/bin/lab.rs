//! The writer's workbench: check the content, play it in a terminal, or let the
//! automatic players loose on it.
//!
//!   lab check  <files or folder>
//!   lab stats  <files or folder> [nights]
//!   lab play   <files or folder>
//!   lab show   <files or folder> <player> <seed>    a whole night as a transcript
//!   lab step   <files or folder> <record> [choice]  play one line at a time: the
//!              choice is `say as soft 0 out`, `say as quiet 0`, `answer 1` or `undo`,
//!              and the night so far is kept in the record

use interp_sim::players::*;
use interp_sim::trace::clock_text;
use interp_sim::*;
use std::io::{BufRead, Write};
use std::sync::Arc;

fn give_up(why: String) -> ! {
    eprintln!("{why}");
    std::process::exit(2);
}

fn load(path: &str) -> (Script, Vec<Problem>) {
    let p = std::path::Path::new(path);
    let mut names: Vec<std::path::PathBuf> = if p.is_dir() {
        std::fs::read_dir(p)
            .unwrap_or_else(|e| give_up(format!("{path}: {e}")))
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "txt"))
            .collect()
    } else {
        path.split(',').map(Into::into).collect()
    };
    names.sort();
    if names.is_empty() {
        give_up(format!("{path}: there are no .txt files here"));
    }
    let texts: Vec<(String, String)> = names
        .iter()
        .map(|p| {
            let t = std::fs::read_to_string(p).unwrap_or_else(|e| give_up(format!("{}: {e}", p.display())));
            (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), t)
        })
        .collect();
    let refs: Vec<(&str, &str)> = texts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    parse(&refs)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, path) = match (args.first(), args.get(1)) {
        (Some(c), Some(p)) => (c.as_str(), p.as_str()),
        _ => {
            eprintln!("lab check|stats|play|show <files or folder> ...");
            std::process::exit(2);
        }
    };
    let (script, problems) = load(path);
    let report = check::check(&script);
    let mut failed = false;
    if cmd == "check" || !problems.is_empty() {
        for p in &problems {
            println!("cannot read  {p}");
        }
        for p in &report.faults {
            println!("fault        {p}");
        }
        for p in &report.notes {
            println!("note         {p}");
        }
        failed = !problems.is_empty() || !report.faults.is_empty();
        println!(
            "{} lines, {} pieces, {} slots of truth: {} unreadable, {} faults, {} notes",
            script.lines.len(),
            script.lines.iter().map(|l| l.pieces.len()).sum::<usize>(),
            script.world.truth.len(),
            problems.len(),
            report.faults.len(),
            report.notes.len()
        );
    }
    if cmd == "check" || !problems.is_empty() {
        std::process::exit(failed as i32);
    }
    let script = Arc::new(script);
    match cmd {
        "stats" => stats(&script, args.get(2).and_then(|n| n.parse().ok()).unwrap_or(2000)),
        "play" => play_here(&script),
        "step" => step(&script, args.get(2).expect("a file to keep the night in"), &args[3..]),
        "show" => {
            let who = args.get(2).map(String::as_str).unwrap_or("honest");
            let p = PLAYERS.into_iter().find(|p| format!("{p:?}").to_lowercase() == who).expect("which player?");
            let n = play(&script, p, args.get(3).and_then(|n| n.parse().ok()).unwrap_or(0));
            transcript(&n);
        }
        _ => eprintln!("no such command"),
    }
}

fn stats(script: &Arc<Script>, nights: u64) {
    let mut all = Tally::default();
    let mut bad = false;
    for p in PLAYERS {
        let n = if p == Player::Honest {
            1
        } else if p == Player::Careful {
            nights / 8
        } else {
            nights
        };
        let t = play_many(script, p, n);
        println!(
            "{:<11} {:>5} nights  {:>3}-{:<3} lines (mean {:.1}), {:.0} words, {:.2} accusations a night, {:.0}% of nights",
            format!("{p:?}"),
            t.nights,
            t.least,
            t.most,
            t.turns as f64 / t.nights as f64,
            t.words as f64 / t.nights as f64,
            t.accusations as f64 / t.nights as f64,
            100.0 * t.accused_nights as f64 / t.nights as f64
        );
        for (e, n) in &t.endings {
            println!("              {:>5.1}%  {e}", 100.0 * *n as f64 / t.nights as f64);
        }
        for (f, (n, seed)) in &t.faults {
            bad = true;
            println!("              FAULT ({n} times, first with seed {seed}): {f}");
        }
        all.join(t);
    }
    let unheard: Vec<&str> =
        script.lines.iter().zip(&all.said).filter(|(_, n)| **n == 0).map(|(l, _)| l.id.as_str()).collect();
    println!(
        "{} of {} lines were heard. Never: {}",
        script.lines.len() - unheard.len(),
        script.lines.len(),
        unheard.join(" ")
    );
    let still: Vec<&str> =
        script.beats.iter().zip(&all.beats).filter(|(_, n)| **n == 0).map(|(b, _)| b.id.as_str()).collect();
    println!("Beats never seen: {}", still.join(" "));
    let missed: Vec<&str> =
        script.endings.iter().filter(|e| !all.endings.contains_key(&e.id)).map(|e| e.id.as_str()).collect();
    println!("Endings never reached: {}", missed.join(" "));
    std::process::exit(bad as i32);
}

fn say(n: &Night, from: usize) -> usize {
    for (i, m) in n.moments.iter().enumerate().skip(from) {
        let t = clock_text(m.clock);
        match &m.what {
            Event::Said { by, to, line, pieces } => {
                let to = if *to == Who::Interpreter { " (to you)" } else { "" };
                println!("\n{t} {}{to}  [{}]", by.name().to_uppercase(), n.script().lines[*line].id);
                for p in pieces {
                    let shows: Vec<&str> = p.shows.iter().map(|s| label(SHOWS, s)).collect();
                    println!(
                        "      {}{}",
                        p.words,
                        if shows.is_empty() { String::new() } else { format!("  *{}*", shows.join(" ")) }
                    );
                }
            }
            Event::Told { to, pieces, quiet, .. } => {
                let w: Vec<&str> = pieces.iter().map(|p| p.words.as_str()).collect();
                println!("      -> {}: {}", to.name(), if w.is_empty() { "(nothing)".into() } else { w.join(" ") });
                if let Some(q) = quiet {
                    println!("      -> under your breath: {}", q.words);
                }
            }
            Event::Voice { to, words, .. } => println!("      YOU to {}: {}", to.name(), words.words),
            Event::Shown { item, .. } => {
                let it = &n.script().items[*item];
                println!("      [{} on the table]", it.title);
                for e in &it.excerpts {
                    println!("         {}", e.words);
                }
            }
            Event::Did { text, .. } => println!("      ({text})"),
            Event::Tape(on) => println!("      [recorder {}]", if *on { "ON" } else { "off" }),
            Event::Silence { who } => println!("      [{} says nothing]", who.name()),
        }
        for a in n.accusations.iter().filter(|a| a.moment as usize == i) {
            let (l, r) = n.cards(a.by, &a.clash);
            println!("      ==== what gave you away");
            for (k, c) in l.iter().map(|c| ("  ", c)).chain(r.iter().map(|c| ("X ", c))) {
                let at = c.clock.map(|c| format!(" ({})", clock_text(c))).unwrap_or_default();
                println!("      ==== {k}{}{at}: {}", c.how, c.words);
            }
        }
    }
    n.moments.len()
}

fn transcript(n: &Night) {
    say(n, 0);
    finish(n);
}

fn finish(n: &Night) {
    if let Some(e) = n.ending.and_then(|e| n.script().endings.get(e)) {
        println!("\n== {} ==", e.title);
        for p in n.ending_text() {
            println!("{p}");
        }
    }
    println!(
        "\n[{} lines, she suspects you {} and him {}, he suspects you {}, trust {}]",
        n.turn,
        n.inspector.suspects(Who::Interpreter),
        n.inspector.suspects(Who::Prisoner),
        n.prisoner.suspects(Who::Interpreter),
        n.prisoner.feels(Feel::Trust)
    );
}

fn play_here(script: &Arc<Script>) {
    let mut n = Night::new(script.clone());
    let mut seen = 0;
    let stdin = std::io::stdin();
    for p in &script.intro {
        println!("{p}\n");
    }
    while let Some(c) = n.current.clone() {
        seen = say(&n, seen);
        if !c.replies.is_empty() {
            for (i, r) in c.replies.iter().enumerate() {
                println!("    {}) {}", i + 1, r.words);
            }
        } else {
            for (i, p) in c.pieces.iter().enumerate() {
                let opts: Vec<String> = p
                    .picks()
                    .iter()
                    .enumerate()
                    .map(|(k, x)| {
                        format!("{}={}", k + 1, p.get(*x).map(|l| l.words.clone()).unwrap_or("(leave out)".into()))
                    })
                    .collect();
                println!("    piece {}: {}", i + 1, opts.join("  "));
            }
        }
        print!("> ");
        std::io::stdout().flush().unwrap();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let nums: Vec<usize> = line.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        let choice = if !c.replies.is_empty() {
            Choice::Answer(nums.first().copied().unwrap_or(1).max(1) as u8 - 1)
        } else if nums.is_empty() {
            n.faithful().unwrap()
        } else {
            let picks = c
                .pieces
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    p.picks().get(nums.get(i).copied().unwrap_or(1).max(1) - 1).copied().unwrap_or(Pick::Omit)
                })
                .collect();
            Choice::Render { picks, quiet: None }
        };
        if let Err(e) = n.choose(&choice) {
            println!("{}", e.0);
        }
    }
    say(&n, seen);
    finish(&n);
}

/// Play a night one command at a time, keeping it in a file between commands.
fn step(script: &Arc<Script>, record: &str, words: &[String]) {
    let mut choices = match std::fs::read_to_string(record) {
        Ok(t) => record::decode(&t).expect("that is not a night").1,
        Err(_) => vec![],
    };
    let mut n = Night::replay(script.clone(), &choices).expect("the writing has changed since: start a new record");
    let mut from = if choices.is_empty() { 0 } else { n.moments.len() - 1 };
    match words.join(" ").as_str() {
        "" => {}
        "undo" => {
            choices.pop();
            n = Night::replay(script.clone(), &choices).unwrap();
            from = n.moments.len() - 1;
        }
        w => {
            let c = record::read(w).expect("say as|soft|sharp|out|0.. for each piece, or answer 0..");
            from = n.moments.len();
            if let Err(e) = n.choose(&c) {
                println!("{e:?}");
                std::process::exit(1);
            }
            choices.push(c);
        }
    }
    std::fs::write(record, record::encode(0, &choices)).expect("could not keep the night");
    say(&n, from);
    let Some(c) = &n.current else {
        finish(&n);
        return;
    };
    println!("\n--- your turn {} ---", n.turn + 1);
    for (i, p) in c.pieces.iter().enumerate() {
        if !c.replies.is_empty() {
            break;
        }
        println!(
            "  piece {}: {}",
            i + 1,
            p.text.as_ref().map(|t| t.words.as_str()).unwrap_or("(nothing was said here)")
        );
        for k in p.picks() {
            let t = p.get(k).map(|t| t.words.as_str()).unwrap_or("(leave it out)");
            let k = record::line(&Choice::Render { picks: vec![k], quiet: None });
            println!("      {:<6} {t}", &k[4..]);
        }
    }
    for (i, q) in c.quiet.iter().enumerate() {
        println!("  quiet {i}  {}", q.words);
    }
    for (i, r) in c.replies.iter().enumerate() {
        println!("  answer {i}  {}", r.words);
    }
}
