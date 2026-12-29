//! Reads the content the way a strict editor would: dead ends, missing replies,
//! lines nobody can reach, and facts that contradict the true story.

use crate::mind::*;
use crate::parse::Problem;
use crate::script::*;
use crate::world::*;

#[derive(Default)]
pub struct Report {
    /// These fail the tests.
    pub faults: Vec<Problem>,
    /// These are worth a look.
    pub notes: Vec<Problem>,
}

struct Checker<'a> {
    s: &'a Script,
    r: Report,
}

pub fn check(s: &Script) -> Report {
    let mut c = Checker { s, r: Report::default() };
    let truth = c.truth();
    c.items(&truth);
    c.lines(&truth);
    c.replies();
    c.conditions();
    c.coverage();
    c.r
}

fn walk(c: &Cond, f: &mut dyn FnMut(&Cond)) {
    f(c);
    match c {
        Cond::Not(x) | Cond::In(_, x) => walk(x, f),
        Cond::Any(v) => v.iter().for_each(|x| walk(x, f)),
        _ => {}
    }
}

impl Checker<'_> {
    fn fault(&mut self, at: usize, what: impl Into<String>) {
        self.r.faults.push(Problem { place: self.s.place(at), what: what.into() });
    }
    fn note(&mut self, at: usize, what: impl Into<String>) {
        self.r.notes.push(Problem { place: self.s.place(at), what: what.into() });
    }

    /// Everything that is really so, including what follows from it.
    fn truth(&mut self) -> Mind {
        let w = &self.s.world;
        let mut all = Mind::new(Who::Inspector);
        for (i, c) in w.truth.iter().enumerate() {
            all.learn(w, c.clone(), 90, vec![Side::Item { item: usize::MAX, excerpt: i }], None, 0);
        }
        let bad: Vec<String> = all
            .clashes
            .iter()
            .map(|c| {
                format!(
                    "the true story contradicts itself: {} against {}",
                    w.show_claim(c.a.as_ref().unwrap()),
                    w.show_claim(c.b.as_ref().unwrap())
                )
            })
            .collect();
        for b in bad {
            self.fault(0, b);
        }
        all
    }

    /// True, false, or nothing in the story says.
    fn verdict(&self, truth: &Mind, c: &Claim) -> Option<bool> {
        let w = &self.s.world;
        if truth.beliefs.iter().any(|b| w.entails(&b.claim, c)) {
            Some(true)
        } else if truth.beliefs.iter().any(|b| w.clash(&b.claim, c)) {
            Some(false)
        } else {
            None
        }
    }

    fn claims_of(t: &Text) -> Vec<&Claim> {
        t.means
            .iter()
            .filter_map(|m| match m {
                Meaning::Claim { what: What::Is(c), .. } => Some(c),
                _ => None,
            })
            .collect()
    }

    fn against_truth(&mut self, truth: &Mind, t: &Text, excused: bool, whose: &str) {
        let mut any_false = false;
        for c in Self::claims_of(t) {
            match self.verdict(truth, c) {
                Some(true) => {}
                Some(false) => {
                    any_false = true;
                    if !excused && !t.lie && !t.mistaken {
                        let what = format!(
                            "{whose} says {} but the true story says otherwise. Mark it \"lie\" or \"mistaken\" if that is meant",
                            self.s.world.show_claim(c)
                        );
                        self.fault(t.at, what);
                    }
                }
                None => {
                    let what = format!("the true story does not say whether {}", self.s.world.show_claim(c));
                    self.fault(t.at, what);
                }
            }
        }
        if (t.lie || t.mistaken) && !any_false && !Self::claims_of(t).is_empty() {
            self.fault(t.at, "marked as untrue, but everything it claims is so");
        }
    }

    fn items(&mut self, truth: &Mind) {
        for i in &self.s.items {
            if i.excerpts.is_empty() {
                self.fault(i.at, format!("{} says nothing", i.id));
            }
            for t in &i.excerpts {
                self.against_truth(truth, t, i.wrong, &i.title);
                if t.words.contains('{') {
                    self.fault(t.at, "a paper cannot quote the night");
                }
            }
        }
    }

    fn lines(&mut self, truth: &Mind) {
        for l in &self.s.lines {
            if l.pieces.is_empty() {
                self.fault(l.at, format!("{} has no words", l.id));
                continue;
            }
            let spoken = l.pieces.iter().filter(|p| p.text.is_some()).count();
            if spoken == 0 {
                self.fault(l.at, format!("{} has only an opening", l.id));
            }
            if spoken > 5 {
                self.note(l.at, format!("{} has {spoken} pieces: more than anyone can hold at once", l.id));
            }
            if l.accuses && (!matches!(l.on, Some(Trigger::Clash(_))) || l.to != Who::Interpreter) {
                self.fault(l.at, format!("{} accuses you without a clash to show", l.id));
            }
            if l.by == Who::Inspector && l.to == Who::Interpreter && l.replies.len() < 2 {
                self.fault(l.at, format!("{} is said to you, but you have fewer than two answers", l.id));
            }
            if l.to != Who::Interpreter && !l.replies.is_empty() {
                self.fault(l.at, format!("{} has replies, but it is not said to you", l.id));
            }
            if !l.replies.is_empty() && !l.replies.iter().any(|r| r.honest) {
                self.fault(l.at, format!("{} has no answer marked honest", l.id));
            }
            for p in &l.pieces {
                let Some(t) = &p.text else {
                    if p.alts.is_empty() {
                        self.fault(p.at, "an opening with nothing to put in it");
                    }
                    continue;
                };
                self.against_truth(truth, t, false, l.by.name());
                if l.replies.is_empty() {
                    let options = p.soft.is_some() as usize + p.sharp.is_some() as usize + p.alts.len();
                    if options == 0 {
                        self.fault(p.at, format!("\"{}\" can only be said as it is or left out", t.words));
                    }
                }
                for x in [Some(t), p.soft.as_ref(), p.sharp.as_ref()].into_iter().flatten().chain(&p.alts) {
                    self.style(x);
                }
            }
            for t in l.quiet.iter().chain(&l.replies) {
                self.style(t);
            }
            let through = l.pieces.iter().flat_map(|p| {
                [p.text.as_ref(), p.soft.as_ref(), p.sharp.as_ref()].into_iter().flatten().chain(&p.alts)
            });
            for t in through.chain(&l.quiet) {
                if !t.settles.is_empty() {
                    self.fault(t.at, "only an answer of your own can settle something");
                }
            }
            for r in &l.replies {
                if r.honest {
                    self.against_truth(truth, r, false, "the honest answer");
                }
            }
        }
    }

    fn style(&mut self, t: &Text) {
        let words = t.words.split_whitespace().count();
        if words > 24 {
            self.note(t.at, format!("{words} words is long for one piece"));
        }
        if t.words.contains('\u{2014}') || t.words.contains(" - ") {
            self.fault(t.at, "no dashes in speech");
        }
        let open = t.words.matches('{').count();
        let known = [
            "{a}", "{b}", "{heard}", "{paper}", "{voice}", "{title}", "{own}", "{told}", "{asked}", "{name}", "{slot}",
        ];
        let good: usize = known.iter().map(|k| t.words.matches(k).count()).sum();
        if open != good {
            self.fault(t.at, "there is a { } here that means nothing");
        }
        // These get quoted again later, so they must not pick up words on the way.
        for k in ["{own}", "{told}", "{asked}"] {
            if t.words.contains(k) && t.words != k {
                self.fault(t.at, format!("{k} has to be a piece of its own"));
            }
        }
        // A name typed with the wrong capital would not be heard.
        for a in &self.s.world.atoms {
            for n in &a.names {
                if t.words.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|x| x == n.to_lowercase())
                    && !self.s.world.names_in(&t.words).iter().any(|x| self.s.world.info(*x).names.contains(n))
                    && n.len() > 3
                {
                    self.note(t.at, format!("is \"{n}\" meant as a name here?"));
                }
            }
        }
    }

    /// Whatever either of them can be asked, by you or by the other, somebody
    /// must have written an answer for.
    fn replies(&mut self) {
        let w = &self.s.world;
        let mut missing: Vec<(usize, String)> = vec![];
        for l in self.s.lines.iter().filter(|l| l.to != Who::Interpreter) {
            let hearer = l.to;
            let texts = l.pieces.iter().flat_map(|p| {
                [p.text.as_ref(), p.soft.as_ref(), p.sharp.as_ref()].into_iter().flatten().chain(&p.alts)
            });
            for t in texts {
                for m in &t.means {
                    if let Meaning::Ask(slot) = m {
                        let answered = self.s.lines.iter().any(|a| {
                            a.by == hearer && a.answers.iter().any(|p| w.match_slot(p, slot, &mut [None; VARS]))
                        });
                        if !answered {
                            missing.push((
                                t.at,
                                format!("the {} can be asked {} and has no answer", hearer.name(), w.show_slot(slot)),
                            ));
                        }
                    }
                }
            }
        }
        for (at, m) in missing {
            self.fault(at, m);
        }
        for who in [Who::Inspector, Who::Prisoner] {
            if !self.s.lines.iter().any(|l| l.by == who && l.answers_any) {
                self.fault(0, format!("the {} has no answer for a question nobody planned", who.name()));
            }
        }
    }

    fn conditions(&mut self) {
        let mut set: Vec<&str> = vec![];
        for l in &self.s.lines {
            let texts = l
                .pieces
                .iter()
                .flat_map(|p| [p.text.as_ref(), p.soft.as_ref(), p.sharp.as_ref()].into_iter().flatten().chain(&p.alts))
                .chain(&l.quiet)
                .chain(&l.replies);
            set.extend(texts.flat_map(|t| t.flags.iter().map(String::as_str)));
        }
        let effects = self.s.lines.iter().flat_map(|l| &l.then).chain(self.s.beats.iter().flat_map(|b| &b.then));
        set.extend(effects.filter_map(|e| match e {
            Effect::Remember(f) => Some(f.as_str()),
            _ => None,
        }));

        let mut found: Vec<(usize, String)> = vec![];
        let mut look = |at: usize, conds: &[Cond], ending: bool| {
            for c in conds {
                walk(c, &mut |c| match c {
                    Cond::In(..) if !ending => {
                        found.push((at, "only endings may look into somebody else's head".into()))
                    }
                    Cond::Remembers(f) if !set.contains(&f.as_str()) => {
                        found.push((at, format!("nothing ever makes anybody remember \"{f}\"")))
                    }
                    _ => {}
                });
            }
        };
        for l in &self.s.lines {
            look(l.at, &l.when, false);
        }
        for b in &self.s.beats {
            look(b.at, &b.when, false);
        }
        for w in &self.s.wants {
            look(w.at, &w.until, false);
            look(w.at, &w.more.iter().map(|m| m.1.clone()).collect::<Vec<_>>(), false);
        }
        for e in &self.s.endings {
            look(e.at, &e.when, true);
            for p in &e.paras {
                look(e.at, &p.only, true);
            }
        }
        for b in self.s.beats.iter().filter(|b| !b.does.is_empty() && !GESTURES.contains(&b.does.as_str())) {
            found.push((b.at, format!("nobody knows how to play \"{}\"", b.does)));
        }
        let turns: Vec<(Who, usize, bool)> = (self.s.beats.iter().map(|b| (b.who, b.at, &b.then)))
            .chain(self.s.lines.iter().map(|l| (l.by, l.at, &l.then)))
            .flat_map(|(who, at, then)| {
                then.iter().filter_map(move |e| match e {
                    Effect::Turn { away } => Some((who, at, *away)),
                    _ => None,
                })
            })
            .collect();
        for (who, at, _) in turns.iter().filter(|t| t.2) {
            if !turns.iter().any(|t| t.0 == *who && !t.2) {
                found.push((*at, format!("the {} turns away and never turns back", who.name())));
            }
        }
        for (at, m) in found {
            self.fault(at, m);
        }
    }

    /// Everything a person can notice has to be noticed by somebody.
    fn coverage(&mut self) {
        use ClashKind::*;
        let seen = |who: Who, k: ClashKind| {
            let f = |f: &ClashFilter| f.kinds.is_empty() || f.kinds.contains(&k);
            self.s.lines.iter().any(|l| l.by == who && matches!(&l.on, Some(Trigger::Clash(x)) if f(x)))
                || self.s.beats.iter().any(|b| b.who == who && b.on.as_ref().is_some_and(f))
        };
        let mut blind = vec![];
        for k in [Facts, Name, Added, Short, Long, Look, Astray, Denial, MineName, MineLength, Sidetalk, Excuse] {
            if !seen(Who::Inspector, k) {
                blind.push((Who::Inspector, k));
            }
        }
        for k in [Misquote, Name, Added, Short, Long, MineName, MineLength] {
            if !seen(Who::Prisoner, k) {
                blind.push((Who::Prisoner, k));
            }
        }
        for (who, k) in blind {
            self.fault(0, format!("the {} never shows that they noticed: {}", who.name(), label(CLASHES, &k)));
        }
        if !self.s.lines.iter().any(|l| l.then.contains(&Effect::End)) {
            self.fault(0, "nobody ever ends the night");
        }
        if !self.s.endings.iter().any(|e| e.when.is_empty()) {
            self.fault(0, "there is no ending for when no other ending fits");
        }
    }
}
