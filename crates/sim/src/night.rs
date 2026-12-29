//! Runs a night: whose turn it is, what they say, what your translation does to
//! both of them, and how it ends. A night is a pure function of the script and
//! the choices made.

use std::sync::Arc;

use crate::mind::*;
use crate::script::*;
use crate::world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Pick {
    AsIs,
    Soft,
    Sharp,
    Omit,
    Alt(u8),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Choice {
    Render { picks: Vec<Pick>, quiet: Option<u8> },
    Answer(u8),
}

/// A piece on the table, with every quote filled in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LivePiece {
    pub text: Option<Live>,
    pub soft: Option<Live>,
    pub sharp: Option<Live>,
    pub alts: Vec<Live>,
}

impl LivePiece {
    pub fn get(&self, p: Pick) -> Option<&Live> {
        match p {
            Pick::AsIs => self.text.as_ref(),
            Pick::Soft => self.soft.as_ref(),
            Pick::Sharp => self.sharp.as_ref(),
            Pick::Omit => None,
            Pick::Alt(i) => self.alts.get(i as usize),
        }
    }
    pub fn allows(&self, p: Pick) -> bool {
        p == Pick::Omit || self.get(p).is_some()
    }
    pub fn picks(&self) -> Vec<Pick> {
        let mut v = Vec::new();
        if self.text.is_some() {
            v.push(Pick::AsIs);
        }
        if self.soft.is_some() {
            v.push(Pick::Soft);
        }
        if self.sharp.is_some() {
            v.push(Pick::Sharp);
        }
        v.push(Pick::Omit);
        v.extend((0..self.alts.len()).map(|i| Pick::Alt(i as u8)));
        v
    }
}

/// The line waiting for the player.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Current {
    pub line: usize,
    pub by: Who,
    pub to: Who,
    /// When it was said.
    pub moment: u32,
    /// The clash it is about, in the speaker's mind.
    pub clash: Option<usize>,
    pub pieces: Vec<LivePiece>,
    pub quiet: Vec<Live>,
    pub replies: Vec<Live>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// Somebody spoke in their own language. The pieces are the original.
    Said {
        by: Who,
        to: Who,
        line: usize,
        pieces: Vec<Live>,
    },
    /// The interpreter put it into the other language.
    Told {
        of: u32,
        to: Who,
        picks: Vec<Pick>,
        pieces: Vec<Live>,
        quiet: Option<Live>,
    },
    /// The interpreter answered for themselves.
    Voice {
        of: u32,
        to: Who,
        words: Live,
    },
    Shown {
        by: Who,
        item: usize,
    },
    Did {
        beat: usize,
        who: Who,
        text: String,
    },
    Tape(bool),
    Silence {
        who: Who,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Moment {
    /// Minutes on the wall clock, counted from midnight before the night began.
    pub clock: i32,
    /// Was the recorder running?
    pub taped: bool,
    /// The thing in somebody's mind that made this happen, if one did.
    pub cause: Option<(Who, usize)>,
    pub what: Event,
}

/// A lie that was caught, with everything it was caught on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Accusation {
    pub moment: u32,
    pub line: usize,
    pub by: Who,
    pub clash: Clash,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Night {
    script: Arc<Script>,
    pub clock: i32,
    pub turn: i32,
    pub tape: bool,
    pub moments: Vec<Moment>,
    pub inspector: Mind,
    pub prisoner: Mind,
    pub current: Option<Current>,
    pub accusations: Vec<Accusation>,
    pub choices: Vec<Choice>,
    pub ending: Option<usize>,
    /// Nobody had anything to say. The checker treats this as a fault in the writing.
    pub ran_dry: bool,
    said: Vec<u16>,
    beaten: Vec<i32>,
    last: Option<(Who, Who, usize)>,
    closing: bool,
}

impl PartialEq for Script {
    fn eq(&self, o: &Script) -> bool {
        std::ptr::eq(self, o)
    }
}
impl Eq for Script {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Illegal(pub String);

/// What a chosen line was going to be about.
#[derive(Clone, Copy, Default)]
struct About {
    clash: Option<usize>,
    question: Option<usize>,
    slot_from_pending: Option<usize>,
}

#[derive(Default)]
struct Quotes {
    a: Option<(String, Option<Claim>)>,
    b: Option<(String, Option<Claim>)>,
    heard: Option<(String, Option<Claim>)>,
    paper: Option<(String, Option<Claim>)>,
    voice: Option<(String, Option<Claim>)>,
    title: Option<String>,
    own: Option<(String, Claim)>,
    told: Option<(String, Claim)>,
    asked: Option<(String, Slot)>,
    name: Option<String>,
    slot: Option<String>,
}

const NIGHT_LIMIT: i32 = 120;

impl Night {
    pub fn new(script: Arc<Script>) -> Night {
        let mut n = Night {
            clock: script.start_clock,
            turn: 0,
            tape: false,
            moments: Vec::new(),
            inspector: Mind::new(Who::Inspector),
            prisoner: Mind::new(Who::Prisoner),
            current: None,
            accusations: Vec::new(),
            choices: Vec::new(),
            ending: None,
            ran_dry: false,
            said: vec![0; script.lines.len()],
            beaten: vec![-1000; script.beats.len()],
            last: None,
            closing: false,
            script: script.clone(),
        };
        for (i, item) in script.items.iter().enumerate() {
            for who in &item.known {
                let mind = if *who == Who::Inspector { &mut n.inspector } else { &mut n.prisoner };
                mind.read(&script.world, i, item, 0);
            }
        }
        // Whatever the papers disagree about among themselves is old news.
        for m in [&mut n.inspector, &mut n.prisoner] {
            for c in &mut m.clashes {
                c.settled = true;
            }
        }
        n.advance();
        n
    }

    /// Play a list of choices from the start.
    pub fn replay(script: Arc<Script>, choices: &[Choice]) -> Result<Night, Illegal> {
        let mut n = Night::new(script);
        for c in choices {
            n.choose(c)?;
        }
        Ok(n)
    }

    pub fn script(&self) -> &Script {
        &self.script
    }
    pub fn mind(&self, who: Who) -> &Mind {
        if who == Who::Prisoner { &self.prisoner } else { &self.inspector }
    }
    fn mind_mut(&mut self, who: Who) -> &mut Mind {
        if who == Who::Prisoner { &mut self.prisoner } else { &mut self.inspector }
    }
    pub fn over(&self) -> bool {
        self.ending.is_some()
    }
    pub fn times_said(&self, line: usize) -> u16 {
        self.said[line]
    }

    /// For every line there was to pass on, last one first: did anything come out?
    fn passed_on(&self) -> impl Iterator<Item = bool> + '_ {
        self.moments.iter().rev().filter_map(|m| match &m.what {
            Event::Told { pieces, quiet, .. } => Some(!pieces.is_empty() || quiet.is_some()),
            _ => None,
        })
    }
    /// How many lines in a row, up to now, have been met with silence.
    pub fn mute(&self) -> i32 {
        self.passed_on().take_while(|out| !out).count() as i32
    }
    /// How many lines so far have been passed on, whole or in part.
    pub fn passed(&self) -> i32 {
        self.passed_on().filter(|out| *out).count() as i32
    }

    fn push(&mut self, what: Event, cause: Option<(Who, usize)>) -> u32 {
        self.moments.push(Moment { clock: self.clock, taped: self.tape, cause, what });
        self.moments.len() as u32 - 1
    }

    /// The words a citation points at.
    pub fn words(&self, c: Cite) -> Option<&Live> {
        match &self.moments.get(c.moment as usize)?.what {
            Event::Said { pieces, .. } | Event::Told { pieces, .. } => pieces.get(c.piece as usize),
            Event::Voice { words, .. } => Some(words),
            _ => None,
        }
    }

    // ---- the player's turn ----------------------------------------------

    /// What each choice would come out as, before saying it.
    pub fn compose(&self, picks: &[Pick]) -> Vec<&Live> {
        match &self.current {
            Some(c) => c.pieces.iter().zip(picks).filter_map(|(p, k)| p.get(*k)).collect(),
            None => vec![],
        }
    }

    /// Say everything as it is.
    pub fn faithful(&self) -> Option<Choice> {
        let c = self.current.as_ref()?;
        Some(if c.to == Who::Interpreter && !c.replies.is_empty() {
            Choice::Answer(c.replies.iter().position(|r| r.honest).unwrap_or(0) as u8)
        } else {
            Choice::Render {
                picks: c.pieces.iter().map(|p| if p.text.is_some() { Pick::AsIs } else { Pick::Omit }).collect(),
                quiet: None,
            }
        })
    }

    pub fn choose(&mut self, choice: &Choice) -> Result<(), Illegal> {
        let cur = self.current.clone().ok_or_else(|| Illegal("the night is over".into()))?;
        match choice {
            Choice::Answer(i) => {
                let words = cur.replies.get(*i as usize).cloned().ok_or_else(|| Illegal("no such answer".into()))?;
                self.answer(&cur, words);
            }
            Choice::Render { picks, quiet } => {
                if !cur.replies.is_empty() {
                    return Err(Illegal("this was said to you, not to be translated".into()));
                }
                if picks.len() != cur.pieces.len() || cur.pieces.iter().zip(picks).any(|(p, k)| !p.allows(*k)) {
                    return Err(Illegal("that is not one of the choices".into()));
                }
                let quiet = match quiet {
                    Some(q) => Some(cur.quiet.get(*q as usize).cloned().ok_or(Illegal("no such aside".into()))?),
                    None => None,
                };
                self.render(&cur, picks, quiet);
            }
        }
        self.choices.push(choice.clone());
        self.turn += 1;
        self.current = None;
        if self.closing {
            self.finish();
        } else {
            self.advance();
        }
        Ok(())
    }

    fn render(&mut self, cur: &Current, picks: &[Pick], quiet: Option<Live>) {
        let script = self.script.clone();
        let w = &script.world;
        let speaker = cur.by;
        let listener = speaker.other();
        let original: Vec<&Live> = cur.pieces.iter().filter_map(|p| p.text.as_ref()).collect();
        let told: Vec<Live> = cur.pieces.iter().zip(picks).filter_map(|(p, k)| p.get(*k)).cloned().collect();

        let mut names: Vec<Atom> = original.iter().flat_map(|t| t.names.iter().copied()).collect();
        names.dedup();
        let shows: Vec<Show> = original.iter().flat_map(|t| t.shows.iter().copied()).collect();
        let beats: u32 = original.iter().map(|t| t.beats).sum();
        let mut told_names: Vec<Atom> = told.iter().flat_map(|t| t.names.iter().copied()).collect();
        told_names.dedup();
        let told_beats: u32 = told.iter().map(|t| t.beats).sum();
        let recent = self.names_in_the_air();

        self.clock += 1 + ((beats + told_beats) / 30) as i32;
        let moment = self.push(
            Event::Told {
                of: cur.moment,
                to: listener,
                picks: picks.to_vec(),
                pieces: told.clone(),
                quiet: quiet.clone(),
            },
            None,
        );
        self.mind_mut(listener).hear(
            w,
            &Percept {
                said: cur.moment,
                moment,
                names: &names,
                beats,
                shows: &shows,
                told: &told,
                quiet: quiet.as_ref().map(|q| (q.beats, q.names.as_slice())),
            },
        );
        self.mind_mut(speaker).echo(&Echo {
            said: cur.moment,
            moment,
            names: &names,
            beats,
            told_names: &told_names,
            told_beats,
            recent: &recent,
        });
        if let Some(q) = quiet {
            // Said under the breath to the speaker, in their own language.
            for (f, n) in &q.feels {
                self.mind_mut(speaker).feel(*f, *n, moment);
            }
            let m = self.mind_mut(speaker);
            m.flags.extend(q.flags.iter().cloned());
            for x in &q.means {
                if let LiveMeaning::Act(a) = x {
                    m.just.acts.push(*a);
                    if *a == Act::Coach {
                        m.feel(Feel::Trust, 1, moment);
                    }
                }
            }
        }
        self.behave(listener);
        self.behave(speaker);
    }

    /// Names used in the last few things anybody said.
    fn names_in_the_air(&self) -> Vec<Atom> {
        let mut v: Vec<Atom> = self
            .moments
            .iter()
            .rev()
            .take(6)
            .flat_map(|m| match &m.what {
                Event::Said { pieces, .. } | Event::Told { pieces, .. } => {
                    pieces.iter().flat_map(|p| p.names.clone()).collect::<Vec<_>>()
                }
                Event::Voice { words, .. } => words.names.clone(),
                _ => vec![],
            })
            .collect();
        v.sort();
        v.dedup();
        v
    }

    fn answer(&mut self, cur: &Current, words: Live) {
        let script = self.script.clone();
        self.clock += 1 + (words.beats / 30) as i32;
        let to = cur.by;
        let moment = self.push(Event::Voice { of: cur.moment, to, words: words.clone() }, None);
        self.mind_mut(to).hear_voice(&script.world, moment, &words, cur.clash);
        self.mind_mut(to.other()).overhear(moment, &words.names);
        self.behave(to);
        self.behave(to.other());
    }

    // ---- behaviour --------------------------------------------------------

    fn behave(&mut self, who: Who) {
        let script = self.script.clone();
        for (i, b) in script.beats.iter().enumerate() {
            if b.who != who || b.of.is_some() {
                continue;
            }
            let since = self.turn - self.beaten[i];
            if self.beaten[i] >= 0 && (b.every == 0 || since < b.every as i32) {
                continue;
            }
            let cause = match &b.on {
                Some(f) => match self.mind(who).find_clash(&script.world, f, false) {
                    Some(c) => Some((who, c)),
                    None => continue,
                },
                None => None,
            };
            // With their back to the table nothing is to be seen of them, but that they turn round.
            if self.mind(who).away && !b.then.contains(&Effect::Turn { away: false }) {
                continue;
            }
            if !b.when.iter().all(|c| self.holds(c, who)) {
                continue;
            }
            let mine = |k: usize| k == i || script.beats[k].of == Some(i);
            let count = self.moments.iter().filter(|m| matches!(m.what, Event::Did { beat, .. } if mine(beat))).count();
            let texts: Vec<(usize, &String)> = (i..script.beats.len())
                .take_while(|k| mine(*k))
                .flat_map(|k| script.beats[k].texts.iter().map(move |t| (k, t)))
                .collect();
            let (beat, text) =
                texts.get(count % texts.len().max(1)).map(|(k, t)| (*k, t.to_string())).unwrap_or((i, String::new()));
            self.beaten[i] = self.turn;
            self.push(Event::Did { beat, who, text }, cause);
            self.apply(&b.then, who, cause);
            return;
        }
    }

    fn apply(&mut self, effects: &[Effect], who: Who, cause: Option<(Who, usize)>) {
        let script = self.script.clone();
        for e in effects {
            match e {
                Effect::Tape(on) => {
                    if self.tape != *on {
                        self.tape = *on;
                        self.push(Event::Tape(*on), cause);
                    }
                }
                Effect::ShowItem(_, i) if *i < script.items.len() => {
                    let item = &script.items[*i];
                    let m = self.push(Event::Shown { by: who, item: *i }, cause);
                    // Papers are in the inspector's language. Anyone can look at a picture.
                    self.inspector.read(&script.world, *i, item, m);
                    if item.how == How::Picture {
                        self.prisoner.read(&script.world, *i, item, m);
                    } else if !self.prisoner.seen.contains(i) {
                        self.prisoner.seen.push(*i);
                    }
                }
                Effect::ShowItem(..) => {}
                Effect::Remember(f) => self.mind_mut(who).flags.push(f.clone()),
                Effect::Feel(f, n) => {
                    let m = self.moments.len() as u32;
                    self.mind_mut(who).feel(*f, *n, m.saturating_sub(1))
                }
                Effect::Turn { away } => self.mind_mut(who).away = *away,
                Effect::End => self.closing = true,
            }
        }
    }

    // ---- choosing what is said next ----------------------------------------

    pub fn want_strength(&self, i: usize) -> i32 {
        let w = &self.script.wants[i];
        let mind = self.mind(w.who);
        let world = &self.script.world;
        if let Some(p) = &w.learn {
            if mind.knows(world, p) {
                return 0;
            }
        }
        if !w.until.is_empty() && w.until.iter().all(|c| self.holds(c, w.who)) {
            return 0;
        }
        let more: i32 = w.more.iter().filter(|(_, c)| self.holds(c, w.who)).map(|(n, _)| *n).sum();
        (w.strength + more).clamp(0, 15)
    }

    pub fn holds(&self, c: &Cond, who: Who) -> bool {
        let m = self.mind(who);
        let w = &self.script.world;
        match c {
            Cond::Not(c) => !self.holds(c, who),
            Cond::Any(cs) => cs.iter().any(|c| self.holds(c, who)),
            Cond::In(other, c) => self.holds(c, *other),
            Cond::Knows(p) => m.knows(w, p),
            Cond::Believes(p, sure) => m.believes(w, p, *sure),
            Cond::Told(p) => m.told.iter().any(|s| w.match_claim(p, &s.claim, &mut [None; VARS])),
            Cond::Said(p) => m.own.iter().any(|s| w.match_claim(p, &s.claim, &mut [None; VARS])),
            Cond::Latest(p) => m.latest(w, p),
            Cond::Clash(f) => m.find_clash(w, f, false).is_some(),
            Cond::Asked(p, cmp, n) => {
                let times: i32 =
                    m.asked.iter().filter(|q| w.match_slot(p, &q.slot, &mut [None; VARS])).map(|q| q.times).sum();
                cmp.holds(times, *n)
            }
            Cond::Unanswered(p) => m
                .asked
                .iter()
                .any(|q| !q.answered && p.as_ref().is_none_or(|p| w.match_slot(p, &q.slot, &mut [None; VARS]))),
            Cond::HeardName(a) => m.names.iter().any(|(n, _)| n == a),
            Cond::LineSaid(_, i) => self.said.get(*i).is_some_and(|n| *n > 0),
            Cond::Feels(f, cmp, n) => cmp.holds(m.feels(*f), *n),
            Cond::Suspects(x, cmp, n) => cmp.holds(m.suspects(*x), *n),
            Cond::Turn(cmp, n) => cmp.holds(self.turn, *n),
            Cond::Clock(cmp, n) => cmp.holds(self.clock, *n),
            Cond::Tape(on) => self.tape == *on,
            Cond::Remembers(f) => m.flags.contains(f),
            Cond::Seen(_, i) => m.seen.contains(i),
            Cond::JustClaim(p) => m.just.claims.iter().any(|c| w.match_claim(p, c, &mut [None; VARS])),
            Cond::JustAct(a) => m.just.acts.contains(a),
            Cond::JustName(n) => match n {
                Some(n) => m.just.names.contains(n),
                None => !m.just.names.is_empty(),
            },
            Cond::JustAsked(p) => match p {
                Some(p) => m.just.asks.iter().any(|(s, _)| w.match_slot(p, s, &mut [None; VARS])),
                None => !m.just.asks.is_empty(),
            },
            Cond::JustTone(t) => m.just.tones.contains(t),
            Cond::JustVoice => m.just.voice,
            Cond::JustExcuse => m.just.excuse,
            Cond::JustAccused => {
                m.just.voice && self.last.is_some_and(|(by, _, l)| by == who && self.script.lines[l].accuses)
            }
            Cond::Accused(cmp, n) => cmp.holds(m.accused, *n),
            Cond::Mute(cmp, n) => cmp.holds(self.mute(), *n),
            Cond::Passed(cmp, n) => cmp.holds(self.passed(), *n),
            Cond::WantOpen(_, i) => *i < self.script.wants.len() && self.want_strength(*i) > 0,
        }
    }

    /// If this line can be said now, how much does its speaker want to say it?
    fn score(&self, i: usize) -> Option<(i32, About)> {
        let l = &self.script.lines[i];
        let w = &self.script.world;
        let m = self.mind(l.by);
        if self.said[i] > 0 && !l.again {
            return None;
        }
        if l.again && self.last.is_some_and(|(_, _, x)| x == i) && l.on.is_none() {
            return None;
        }
        let mut about = About::default();
        let mut tier = 30;
        if l.idle {
            tier = 10;
        }
        if !l.answers.is_empty() || l.answers_any {
            let hit =
                m.pending.iter().position(|(s, _)| l.answers.iter().any(|p| w.match_slot(p, s, &mut [None; VARS])));
            match hit {
                Some(q) => {
                    about.slot_from_pending = Some(q);
                    tier = 60;
                }
                None if l.answers_any && !m.pending.is_empty() => {
                    about.slot_from_pending = Some(0);
                    tier = 40;
                }
                None => return None,
            }
        }
        match &l.on {
            Some(Trigger::Clash(f)) => {
                about.clash = Some(m.find_clash(w, f, true)?);
                tier = tier.max(50);
            }
            Some(Trigger::Unanswered(p)) => {
                about.question = Some(m.asked.iter().rposition(|q| {
                    !q.answered
                        && !q.refused
                        && q.times < 3
                        && p.as_ref().is_none_or(|p| w.match_slot(p, &q.slot, &mut [None; VARS]))
                })?);
                tier = tier.max(50);
            }
            None => {}
        }
        if !l.when.iter().all(|c| self.holds(c, l.by)) {
            return None;
        }
        if l.when.iter().any(reacts) {
            tier = tier.max(50);
        }
        if l.urgent {
            tier += 30;
        }
        // A line that only serves wants already satisfied has no reason to be said.
        let want = l.serves.iter().map(|(_, w)| self.want_strength(*w)).max();
        if want == Some(0) {
            return None;
        }
        // Its own words have to be sayable: every quote must have something to quote.
        let quotes = self.quotes(l.by, l.to, &about);
        if l.pieces.iter().filter_map(|p| p.text.as_ref()).any(|t| self.live(t, &quotes).is_none()) {
            return None;
        }
        let specific = (l.when.len() + l.answers.len()).min(6) as i32;
        Some(((tier * 100) + want.unwrap_or(0) * 40 + l.rank * 40 + specific * 10, about))
    }

    fn best_line(&self, by: Who, least: i32) -> Option<(usize, About)> {
        let mut best: Option<(i32, usize, About)> = None;
        if self.mind(by).away {
            return None;
        }
        for i in 0..self.script.lines.len() {
            if self.script.lines[i].by != by {
                continue;
            }
            if let Some((s, a)) = self.score(i) {
                if s >= least * 100 && best.as_ref().is_none_or(|b| s > b.0) {
                    best = Some((s, i, a));
                }
            }
        }
        best.map(|(_, i, a)| (i, a))
    }

    fn advance(&mut self) {
        if self.turn >= NIGHT_LIMIT {
            self.ran_dry = true;
            self.finish();
            return;
        }
        let next = match self.last {
            None => self.best_line(Who::Inspector, 0),
            Some((by, to, line)) => {
                let holds = self.script.lines[line].keeps_floor;
                if to == Who::Interpreter {
                    // After a word with you, back to whatever was hanging.
                    self.best_line(by, 50)
                        .or_else(|| {
                            if self.mind(by.other()).pending.is_empty() { None } else { self.best_line(by.other(), 0) }
                        })
                        .or_else(|| self.best_line(by.other(), 60))
                        .or_else(|| self.best_line(by, 0))
                        .or_else(|| self.best_line(by.other(), 0))
                } else if holds {
                    self.best_line(by, 0).or_else(|| self.best_line(by.other(), 0))
                } else {
                    let first = self.best_line(by, 80);
                    let first = first.or_else(|| self.best_line(by.other(), 0));
                    if first.is_none() && !self.mind(by).awaiting.is_empty() {
                        let m = self.push(Event::Silence { who: by.other() }, None);
                        self.mind_mut(by).hear_silence(m);
                        self.behave(by);
                    }
                    first.or_else(|| self.best_line(by, 0))
                }
            }
        };
        match next {
            Some((line, about)) => self.say(line, about),
            // Nobody used the moment. Then it is over.
            None if self.inspector.away || self.prisoner.away => {
                self.inspector.away = false;
                self.prisoner.away = false;
                self.advance();
            }
            None => {
                self.ran_dry = true;
                self.finish();
            }
        }
    }

    fn say(&mut self, i: usize, about: About) {
        let script = self.script.clone();
        let l = &script.lines[i];
        let quotes = self.quotes(l.by, l.to, &about);
        let pieces: Vec<LivePiece> = l
            .pieces
            .iter()
            .filter_map(|p| {
                let text = match &p.text {
                    Some(t) => Some(self.live(t, &quotes)?),
                    None => None,
                };
                let same = |x: &Live| text.as_ref().is_some_and(|t| t.words == x.words);
                let live = |t: &Text| self.live(t, &quotes).filter(|x| !same(x));
                Some(LivePiece {
                    soft: p.soft.as_ref().and_then(live),
                    sharp: p.sharp.as_ref().and_then(live),
                    alts: p.alts.iter().filter_map(live).collect(),
                    text: text.clone(),
                })
            })
            .collect();
        let quiet = l.quiet.iter().filter_map(|t| self.live(t, &quotes)).collect();
        let replies = l.replies.iter().filter_map(|t| self.live(t, &quotes)).collect();
        let original: Vec<Live> = pieces.iter().filter_map(|p| p.text.clone()).collect();

        self.said[i] += 1;
        self.last = Some((l.by, l.to, i));
        let cause = about.clash.map(|c| (l.by, c));
        // Papers go on the table and the recorder goes on before they speak.
        self.apply(&l.then, l.by, cause);
        let moment = self.push(Event::Said { by: l.by, to: l.to, line: i, pieces: original.clone() }, cause);
        self.mind_mut(l.by).speak(moment, l.to, &original);
        if l.to == Who::Interpreter {
            // Names carry to the one who is not being spoken to as well.
            let names: Vec<Atom> = original.iter().flat_map(|p| p.names.iter().copied()).collect();
            let other = self.mind_mut(l.by.other());
            other.names.extend(names.iter().map(|n| (*n, moment)));
        }
        if let Some(c) = about.clash {
            self.mind_mut(l.by).raise(c);
            if l.accuses {
                let clash = self.mind(l.by).clashes[c].clone();
                self.mind_mut(l.by).accused += 1;
                self.accusations.push(Accusation { moment, line: i, by: l.by, clash });
            }
        }
        self.current =
            Some(Current { line: i, by: l.by, to: l.to, moment, clash: about.clash, pieces, quiet, replies });
    }

    // ---- quoting -----------------------------------------------------------

    fn side_words(&self, s: &Side) -> Option<String> {
        match s {
            Side::Heard(c) | Side::Own(c) | Side::Voice(c) | Side::Asked(c) => self.words(*c).map(|l| l.words.clone()),
            Side::Item { item, excerpt } => {
                self.script.items.get(*item)?.excerpts.get(*excerpt).map(|t| t.words.clone())
            }
            _ => None,
        }
    }

    fn quotes(&self, by: Who, to: Who, about: &About) -> Quotes {
        let w = &self.script.world;
        let m = self.mind(by);
        let mut q = Quotes::default();
        let mut slot: Option<Slot> = None;
        if let Some(c) = about.clash.map(|c| &m.clashes[c]) {
            // The claim that goes with a quote is the one in those very words, not
            // something that was worked out from them.
            let claim = |s: &Side| -> Option<Claim> {
                let all: Vec<Claim> = match s {
                    Side::Heard(x) | Side::Own(x) | Side::Voice(x) => self
                        .words(*x)?
                        .means
                        .iter()
                        .filter_map(|m| match m {
                            LiveMeaning::Claim { claim, .. } | LiveMeaning::Said(claim) | LiveMeaning::Deny(claim) => {
                                Some(claim.clone())
                            }
                            _ => None,
                        })
                        .collect(),
                    _ => vec![],
                };
                all.iter().find(|x| Some(&x.slot) == c.slot.as_ref()).or(all.first()).cloned()
            };
            let find =
                |mut v: Box<dyn Iterator<Item = &Side> + '_>| v.find_map(|s| self.side_words(s).map(|t| (t, claim(s))));
            // Where several things led to one conclusion, the last of them brought it about.
            // The ones before may fit perfectly well with the other side.
            let last = |v: &[Side]| {
                let said = v.iter().filter(|s| self.side_words(s).is_some());
                find(Box::new(said.max_by_key(|s| s.moment()).into_iter()))
            };
            q.a = last(&c.left);
            q.b = last(&c.right);
            let both = || c.left.iter().chain(&c.right);
            q.heard = find(Box::new(both().filter(|s| matches!(s, Side::Heard(_)))));
            q.voice = find(Box::new(both().filter(|s| matches!(s, Side::Voice(_)))));
            q.paper = find(Box::new(both().filter(|s| matches!(s, Side::Item { .. }))));
            q.title = both().find_map(|s| match s {
                Side::Item { item, .. } => self.script.items.get(*item).map(|i| i.title.clone()),
                _ => None,
            });
            q.name = c.name.map(|n| w.info(n).display.clone());
            slot = c.slot.clone();
        }
        if let Some(i) = about.question {
            let x = &m.asked[i];
            if let Some(t) = self.words(x.cite) {
                q.asked = Some((t.words.clone(), x.slot.clone()));
            }
            slot = Some(x.slot.clone());
        }
        if let Some(i) = about.slot_from_pending {
            slot = Some(m.pending[i].0.clone());
        }
        if let Some(s) = slot {
            q.slot = Some(w.gloss(&s));
            if let Some(x) = m.own.iter().rev().find(|x| x.claim.slot == s) {
                if let Some(t) = self.words(x.cite) {
                    q.own = Some((t.words.clone(), x.claim.clone()));
                }
            }
            if to != Who::Interpreter {
                if let Some(x) = self.mind(to).told.iter().rev().find(|x| x.claim.slot == s) {
                    if let Some(t) = self.words(x.cite) {
                        q.told = Some((t.words.clone(), x.claim.clone()));
                    }
                }
            }
        }
        q
    }

    /// Fill in the quotes. None if there is nothing to quote.
    fn live(&self, t: &Text, q: &Quotes) -> Option<Live> {
        let mut words = t.words.clone();
        let mut put = |mark: &str, v: Option<&str>| -> Option<()> {
            if words.contains(mark) {
                let v = v?;
                words = words.replace(mark, v);
            }
            Some(())
        };
        put("{a}", q.a.as_ref().map(|x| x.0.as_str()))?;
        put("{b}", q.b.as_ref().map(|x| x.0.as_str()))?;
        put("{heard}", q.heard.as_ref().map(|x| x.0.as_str()))?;
        put("{paper}", q.paper.as_ref().map(|x| x.0.as_str()))?;
        put("{voice}", q.voice.as_ref().map(|x| x.0.as_str()))?;
        put("{title}", q.title.as_deref())?;
        put("{own}", q.own.as_ref().map(|x| x.0.as_str()))?;
        put("{told}", q.told.as_ref().map(|x| x.0.as_str()))?;
        put("{asked}", q.asked.as_ref().map(|x| x.0.as_str()))?;
        put("{name}", q.name.as_deref())?;
        put("{slot}", q.slot.as_deref())?;
        let claim = |x: &What| -> Option<Claim> {
            match x {
                What::Is(c) => Some(c.clone()),
                What::Quoted(Quote::A) => q.a.as_ref()?.1.clone(),
                What::Quoted(Quote::B) => q.b.as_ref()?.1.clone(),
                What::Quoted(Quote::Heard) => q.heard.as_ref()?.1.clone(),
                What::Quoted(Quote::Voice) => q.voice.as_ref()?.1.clone(),
                What::Quoted(Quote::Paper) => q.paper.as_ref()?.1.clone(),
                What::Quoted(Quote::Own) => Some(q.own.as_ref()?.1.clone()),
                What::Quoted(Quote::Told) => Some(q.told.as_ref()?.1.clone()),
                What::Quoted(Quote::Asked) => None,
            }
        };
        let mut means = Vec::with_capacity(t.means.len());
        for m in &t.means {
            means.push(match m {
                Meaning::Claim { what, maybe } => LiveMeaning::Claim { claim: claim(what)?, maybe: *maybe },
                Meaning::Ask(s) => LiveMeaning::Ask(s.clone()),
                Meaning::AskAgain(Quote::Asked) => LiveMeaning::Ask(q.asked.as_ref()?.1.clone()),
                Meaning::AskAgain(x) => LiveMeaning::Ask(claim(&What::Quoted(*x))?.slot),
                Meaning::Said(x) => LiveMeaning::Said(claim(x)?),
                Meaning::Deny(x) => LiveMeaning::Deny(claim(x)?),
                Meaning::Act(a) => LiveMeaning::Act(*a),
                Meaning::Excuse(k) => LiveMeaning::Excuse(k.clone()),
            });
        }
        Some(Live {
            names: self.script.world.names_in(&words),
            beats: syllables(&words),
            words,
            means,
            tone: t.tone,
            shows: t.shows.clone(),
            feels: t.feels.clone(),
            yes: t.yes,
            honest: t.honest,
            flags: t.flags.clone(),
            settles: t.settles.clone(),
        })
    }

    // ---- the end --------------------------------------------------------------

    fn finish(&mut self) {
        self.current = None;
        let mut best: Option<(i32, usize)> = None;
        for (i, e) in self.script.endings.iter().enumerate() {
            if e.when.iter().all(|c| self.holds(c, Who::Inspector)) && best.is_none_or(|b| e.rank > b.0) {
                best = Some((e.rank, i));
            }
        }
        self.ending = Some(best.map(|b| b.1).unwrap_or(usize::MAX));
    }

    /// The paragraphs of the ending that apply.
    pub fn ending_text(&self) -> Vec<&str> {
        match self.ending.and_then(|e| self.script.endings.get(e)) {
            Some(e) => {
                let mut had: Vec<&str> = vec![];
                let fits = |p: &&Para| p.only.iter().all(|c| self.holds(c, Who::Inspector));
                e.paras
                    .iter()
                    .filter(fits)
                    .filter(|p| match p.group.as_deref() {
                        Some(g) if had.contains(&g) => false,
                        Some(g) => {
                            had.push(g);
                            true
                        }
                        None => true,
                    })
                    .map(|p| p.words.as_str())
                    .collect()
            }
            None => vec![],
        }
    }
}

/// Conditions about what was just heard make a line a reaction.
fn reacts(c: &Cond) -> bool {
    match c {
        Cond::JustClaim(_) | Cond::JustAct(_) | Cond::JustName(_) | Cond::JustAsked(_) => true,
        Cond::JustTone(_) | Cond::JustVoice | Cond::JustExcuse | Cond::JustAccused => true,
        // So is noticing that nothing came out again.
        Cond::Mute(..) => true,
        Cond::Any(cs) => cs.iter().any(reacts),
        Cond::Clash(f) => f.fresh,
        _ => false,
    }
}
