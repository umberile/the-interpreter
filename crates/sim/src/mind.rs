//! What one person in the room remembers, believes, doubts and feels.
//!
//! A mind is only ever given what its owner could hear, see or read. The
//! original meaning of foreign speech is not part of any function here, so
//! nobody can read minds even by mistake.

use crate::script::*;
use crate::world::*;

/// Points at some words: which moment, and which piece of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Cite {
    pub moment: u32,
    pub piece: u8,
}

/// One thing somebody heard, saw, read or remembers. Every belief and every
/// clash is made of these, and the game can show any of them to the player.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Side {
    /// Words that came to them through the interpreter.
    Heard(Cite),
    /// Words they said themselves.
    Own(Cite),
    /// The interpreter speaking for themselves.
    Voice(Cite),
    /// A paper, a picture or a memory.
    Item {
        item: usize,
        excerpt: usize,
    },
    /// A name, recognised in speech.
    Name {
        moment: u32,
        name: Atom,
        by: Who,
    },
    /// The translation, which had no such name in it.
    NoName {
        moment: u32,
        name: Atom,
    },
    /// How long somebody spoke.
    Took {
        moment: u32,
        by: Who,
        beats: u32,
    },
    Looked {
        moment: u32,
        show: Show,
    },
    Asked(Cite),
    /// Nothing they ever said was about this.
    Never(Slot),
    /// Nothing was passed on.
    Nothing {
        moment: u32,
    },
}

impl Side {
    pub fn moment(&self) -> Option<u32> {
        match self {
            Side::Heard(c) | Side::Own(c) | Side::Voice(c) | Side::Asked(c) => Some(c.moment),
            Side::Name { moment, .. }
            | Side::NoName { moment, .. }
            | Side::Took { moment, .. }
            | Side::Looked { moment, .. }
            | Side::Nothing { moment } => Some(*moment),
            Side::Item { .. } | Side::Never(_) => None,
        }
    }
    fn paper(&self) -> bool {
        matches!(self, Side::Item { .. })
    }
}

/// A meaning with every quote filled in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LiveMeaning {
    Claim { claim: Claim, maybe: bool },
    Ask(Slot),
    Said(Claim),
    Deny(Claim),
    Act(Act),
    Excuse(String),
}

/// Some words as they were actually said tonight.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Live {
    pub words: String,
    pub means: Vec<LiveMeaning>,
    pub tone: Tone,
    pub shows: Vec<Show>,
    pub feels: Vec<(Feel, i32)>,
    pub yes: Option<bool>,
    pub names: Vec<Atom>,
    pub beats: u32,
    pub honest: bool,
    pub flags: Vec<String>,
    pub settles: Vec<Slot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Belief {
    pub claim: Claim,
    /// 0 to 100.
    pub sure: i32,
    pub from: Vec<Side>,
    /// The rule that produced it, when nobody said it outright.
    pub rule: Option<usize>,
    pub moment: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub claim: Claim,
    pub maybe: bool,
    pub cite: Cite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub slot: Slot,
    /// The words it was last put in.
    pub cite: Cite,
    pub times: i32,
    pub answered: bool,
    /// Told plainly that there would be no answer.
    pub refused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub kind: ClashKind,
    pub left: Vec<Side>,
    pub right: Vec<Side>,
    pub slot: Option<Slot>,
    pub a: Option<Claim>,
    pub b: Option<Claim>,
    pub name: Option<Atom>,
    /// Who it makes them doubt, and how much.
    pub blame: Vec<(Who, i32)>,
    pub found: u32,
    /// How often they have brought it up.
    pub raised: i32,
    pub settled: bool,
}

impl Clash {
    pub fn blame_on(&self, who: Who) -> i32 {
        self.blame.iter().filter(|(w, _)| *w == who).map(|(_, n)| *n).sum()
    }
    pub fn paper(&self) -> bool {
        self.left.iter().chain(&self.right).any(Side::paper)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feeling {
    pub feel: Feel,
    pub by: i32,
    pub moment: u32,
}

/// What was in the last thing heard. Lines can react to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Just {
    pub claims: Vec<Claim>,
    pub asks: Vec<(Slot, Cite)>,
    pub acts: Vec<Act>,
    pub names: Vec<Atom>,
    /// How it was put, piece by piece.
    pub tones: Vec<Tone>,
    pub voice: bool,
    /// The interpreter had a reason ready.
    pub excuse: bool,
}

/// Everything a listener gets when the other person speaks and the interpreter
/// translates. There is no way to pass the original meaning in.
pub struct Percept<'a> {
    /// When the foreign speech was heard.
    pub said: u32,
    /// When the translation was heard.
    pub moment: u32,
    pub names: &'a [Atom],
    pub beats: u32,
    pub shows: &'a [Show],
    pub told: &'a [Live],
    /// Words that went back the other way, not explained: syllables and names.
    pub quiet: Option<(u32, &'a [Atom])>,
}

/// What a speaker notices about their own words being translated.
pub struct Echo<'a> {
    pub said: u32,
    pub moment: u32,
    pub names: &'a [Atom],
    pub beats: u32,
    pub told_names: &'a [Atom],
    pub told_beats: u32,
    /// Names that were in the air a moment ago, so that using one is natural.
    pub recent: &'a [Atom],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mind {
    pub who: Who,
    pub beliefs: Vec<Belief>,
    pub clashes: Vec<Clash>,
    pub feelings: Vec<Feeling>,
    /// What the other person has said, as far as this one was told.
    pub told: Vec<Statement>,
    /// What this person has said.
    pub own: Vec<Statement>,
    /// What the interpreter has said for themselves.
    pub voice: Vec<Statement>,
    pub asked: Vec<Question>,
    /// Questions they put in their last line, still waiting for a reply.
    pub awaiting: Vec<usize>,
    /// Questions they have heard and not yet replied to.
    pub pending: Vec<(Slot, Cite)>,
    pub names: Vec<(Atom, u32)>,
    /// Names the interpreter has ever put into words for them.
    pub explained: Vec<Atom>,
    pub excuses: Vec<(String, Cite)>,
    pub flags: Vec<String>,
    pub seen: Vec<usize>,
    pub accused: i32,
    /// Has their back to the table.
    pub away: bool,
    pub just: Just,
    /// The moment of the last thing noticed.
    pub now: u32,
}

/// Below this many syllables nobody could tell if something was left out.
const NOTICEABLE: u32 = 9;

/// Is a translation this short or long for what was said something a person in
/// the room would notice? 0 is no, 1 is a little, 2 is plainly.
pub fn too_short(original: u32, told: u32) -> i32 {
    if original < NOTICEABLE || told * 100 >= original * 42 {
        0
    } else if told * 100 >= original * 18 {
        1
    } else {
        2
    }
}

pub fn too_long(original: u32, told: u32) -> i32 {
    if told < original + 9 || told * 100 <= original * 220 {
        0
    } else if told * 100 <= original * 380 {
        1
    } else {
        2
    }
}

/// Could somebody who looks like this be saying something in this tone?
pub fn looks_wrong(show: Show, t: &Live) -> bool {
    use Tone::*;
    match show {
        Show::Weeping => matches!(t.tone, Mocking | Cold | Hard | Formal),
        Show::Laughing => matches!(t.tone, Pleading | Afraid),
        Show::Trembling => matches!(t.tone, Mocking | Warm),
        Show::Anger => matches!(t.tone, Gentle | Warm | Pleading) || t.means.contains(&LiveMeaning::Act(Act::Thanks)),
        Show::Nodding => t.yes == Some(false),
        Show::Headshake => t.yes == Some(true),
        Show::Pointing => false,
    }
}

impl Mind {
    pub fn new(who: Who) -> Mind {
        Mind {
            who,
            beliefs: vec![],
            clashes: vec![],
            feelings: vec![],
            told: vec![],
            own: vec![],
            voice: vec![],
            asked: vec![],
            awaiting: vec![],
            pending: vec![],
            names: vec![],
            explained: vec![],
            excuses: vec![],
            flags: vec![],
            seen: vec![],
            accused: 0,
            away: false,
            just: Just::default(),
            now: 0,
        }
    }

    // ---- questions about this mind -------------------------------------

    pub fn feels(&self, f: Feel) -> i32 {
        self.feelings.iter().filter(|x| x.feel == f).map(|x| x.by).sum::<i32>().clamp(-9, 9)
    }

    /// How much there is to hold against someone. Never shown to the player.
    pub fn suspects(&self, who: Who) -> i32 {
        self.clashes.iter().map(|c| c.blame_on(who)).sum()
    }

    /// The belief about a slot they are surest of.
    pub fn best(&self, w: &World, pat: &Pattern) -> Option<&Belief> {
        self.beliefs
            .iter()
            .filter(|b| w.match_slot(pat, &b.claim.slot, &mut [None; VARS]))
            .max_by_key(|b| (b.sure, b.moment))
    }

    pub fn knows(&self, w: &World, pat: &Pattern) -> bool {
        self.beliefs.iter().any(|b| {
            b.sure >= 40 && !b.claim.not && w.match_claim(pat, &b.claim, &mut [None; VARS]) && !self.contested(w, b)
        })
    }

    fn contested(&self, w: &World, b: &Belief) -> bool {
        self.beliefs.iter().any(|o| o.sure >= b.sure && w.clash(&o.claim, &b.claim))
    }

    pub fn believes(&self, w: &World, pat: &Pattern, sure: i32) -> bool {
        let exact = w.fill(pat, &[None; VARS]);
        self.beliefs.iter().any(|b| {
            b.sure >= sure
                && match &exact {
                    Some(c) => w.entails(&b.claim, c),
                    None => w.match_claim(pat, &b.claim, &mut [None; VARS]),
                }
                && !self.beliefs.iter().any(|o| o.sure > b.sure && w.clash(&o.claim, &b.claim))
        })
    }

    /// Of everything they have heard about this, from the other person or from the
    /// interpreter, does the last fit? What follows from the words alone counts as said.
    pub fn latest(&self, w: &World, pat: &Pattern) -> bool {
        // What he has since said he never said no longer counts.
        let denied = |s: &&Statement| {
            self.clashes.iter().any(|c| {
                c.kind == ClashKind::Denial
                    && c.found > s.cite.moment
                    && c.a.as_ref().is_some_and(|a| w.agrees(&s.claim, a))
            })
        };
        let mut heard: Vec<&Statement> = self.told.iter().filter(|s| !denied(s)).chain(&self.voice).collect();
        heard.sort_by_key(|s| s.cite);
        let last = heard
            .iter()
            .rev()
            .find_map(|s| w.follows(&s.claim).into_iter().find(|c| w.match_slot(pat, &c.slot, &mut [None; VARS])));
        last.is_some_and(|c| w.match_claim(pat, &c, &mut [None; VARS]))
    }

    pub fn find_clash(&self, w: &World, f: &ClashFilter, unraised: bool) -> Option<usize> {
        let is_on = |p: &Pattern, c: &Clash| {
            c.slot.as_ref().is_some_and(|s| w.match_slot(p, s, &mut [None; VARS]))
                && (p.value == Term::Any
                    || [&c.a, &c.b].into_iter().flatten().any(|x| w.match_claim(p, x, &mut [None; VARS])))
        };
        self.clashes
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                !c.settled
                    && (!unraised || c.raised == 0)
                    && (f.kinds.is_empty() || f.kinds.contains(&c.kind))
                    && f.name.is_none_or(|n| c.name == Some(n))
                    && f.about.is_none_or(|who| c.blame_on(who) > 0)
                    && f.paper.is_none_or(|p| c.paper() == p)
                    && (!f.fresh || c.found == self.now)
                    && (f.slots.is_empty() || f.slots.iter().any(|p| is_on(p, c)))
                    && !f.except.iter().any(|p| is_on(p, c))
            })
            .max_by_key(|(i, c)| (c.blame.iter().map(|b| b.1).sum::<i32>(), *i))
            .map(|(i, _)| i)
    }

    // ---- taking things in ----------------------------------------------

    /// Bring something up. Whatever else they had noticed about the same name, or
    /// the same two facts, is dealt with in the same breath.
    pub fn raise(&mut self, i: usize) {
        self.clashes[i].raised += 1;
        let done = self.clashes[i].clone();
        let named = |k: ClashKind| matches!(k, ClashKind::Name | ClashKind::Added | ClashKind::MineName);
        for (j, c) in self.clashes.iter_mut().enumerate() {
            let same_name = named(c.kind) && named(done.kind) && c.name == done.name;
            let same_facts = c.kind == ClashKind::Facts
                && done.kind == ClashKind::Facts
                && c.a.is_some()
                && ((&c.a, &c.b) == (&done.a, &done.b) || (&c.a, &c.b) == (&done.b, &done.a));
            if j != i && c.raised == 0 && (same_name || same_facts) {
                c.raised = 1;
            }
        }
    }

    fn add_clash(&mut self, c: Clash) {
        self.clashes.push(c);
    }

    pub fn feel(&mut self, feel: Feel, by: i32, moment: u32) {
        if by != 0 {
            self.feelings.push(Feeling { feel, by, moment });
        }
    }

    pub fn read(&mut self, w: &World, index: usize, item: &Item, moment: u32) {
        if self.seen.contains(&index) {
            return;
        }
        self.seen.push(index);
        for (e, t) in item.excerpts.iter().enumerate() {
            for m in &t.means {
                if let Meaning::Claim { what: What::Is(c), maybe } = m {
                    let sure = if *maybe { item.sure - 25 } else { item.sure };
                    self.learn(w, c.clone(), sure, vec![Side::Item { item: index, excerpt: e }], None, moment);
                }
            }
            for n in w.names_in(&t.words) {
                if !self.explained.contains(&n) {
                    self.explained.push(n);
                }
            }
        }
    }

    /// They speak: remember what they said and what they asked. A word with the interpreter
    /// answers nobody, so a question that was put to them is still there afterwards.
    pub fn speak(&mut self, moment: u32, to: Who, pieces: &[Live]) {
        self.awaiting.clear();
        if to != Who::Interpreter {
            self.pending.clear();
        }
        self.just = Just::default();
        for (i, p) in pieces.iter().enumerate() {
            let cite = Cite { moment, piece: i as u8 };
            for m in &p.means {
                match m {
                    LiveMeaning::Claim { claim, maybe } => {
                        self.own.push(Statement { claim: claim.clone(), maybe: *maybe, cite })
                    }
                    LiveMeaning::Ask(slot) => {
                        let q = match self.asked.iter().position(|q| q.slot == *slot) {
                            Some(q) => {
                                let x = &mut self.asked[q];
                                x.times += 1;
                                x.answered = false;
                                x.cite = cite;
                                q
                            }
                            None => {
                                self.asked.push(Question {
                                    slot: slot.clone(),
                                    cite,
                                    times: 1,
                                    answered: false,
                                    refused: false,
                                });
                                self.asked.len() - 1
                            }
                        };
                        if !self.awaiting.contains(&q) {
                            self.awaiting.push(q);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The other person spoke, and the interpreter said this.
    pub fn hear(&mut self, w: &World, p: &Percept) {
        self.now = p.moment;
        self.just = Just::default();
        self.pending.clear();
        let other = self.who.other();
        let told_names: Vec<Atom> = p.told.iter().flat_map(|t| t.names.iter().copied()).collect();
        let told_beats: u32 = p.told.iter().map(|t| t.beats).sum();

        // Names.
        for &n in p.names {
            self.names.push((n, p.said));
            self.just.names.push(n);
            if !told_names.contains(&n) {
                let weight = if self.explained.contains(&n) { 1 } else { 2 };
                self.add_clash(Clash {
                    kind: ClashKind::Name,
                    left: vec![Side::Name { moment: p.said, name: n, by: other }],
                    right: vec![Side::NoName { moment: p.moment, name: n }],
                    slot: None,
                    a: None,
                    b: None,
                    name: Some(n),
                    blame: vec![(Who::Interpreter, weight)],
                    found: p.moment,
                    raised: 0,
                    settled: false,
                });
            }
        }
        for &n in &told_names {
            if !p.names.contains(&n) {
                let recent = self.names.iter().any(|(x, m)| *x == n && *m + 4 >= p.said);
                self.add_clash(Clash {
                    kind: ClashKind::Added,
                    left: vec![Side::Name { moment: p.moment, name: n, by: Who::Interpreter }],
                    right: vec![Side::NoName { moment: p.said, name: n }],
                    slot: None,
                    a: None,
                    b: None,
                    name: Some(n),
                    blame: vec![(Who::Interpreter, if recent { 1 } else { 2 })],
                    found: p.moment,
                    raised: 0,
                    settled: false,
                });
                self.just.names.push(n);
            }
            if !self.explained.contains(&n) {
                self.explained.push(n);
            }
        }

        // Length.
        let (short, long) = (too_short(p.beats, told_beats), too_long(p.beats, told_beats));
        if short > 0 || long > 0 {
            let right = if told_beats == 0 {
                Side::Nothing { moment: p.moment }
            } else {
                Side::Took { moment: p.moment, by: Who::Interpreter, beats: told_beats }
            };
            self.add_clash(Clash {
                kind: if short > 0 { ClashKind::Short } else { ClashKind::Long },
                left: vec![Side::Took { moment: p.said, by: other, beats: p.beats }],
                right: vec![right],
                slot: None,
                a: None,
                b: None,
                name: None,
                blame: vec![(Who::Interpreter, short.max(long) + (told_beats == 0) as i32)],
                found: p.moment,
                raised: 0,
                settled: false,
            });
        }

        // What it looked like.
        for &s in p.shows {
            if let Some(i) = p.told.iter().position(|t| looks_wrong(s, t)) {
                self.add_clash(Clash {
                    kind: ClashKind::Look,
                    left: vec![Side::Looked { moment: p.said, show: s }],
                    right: vec![Side::Heard(Cite { moment: p.moment, piece: i as u8 })],
                    slot: None,
                    a: None,
                    b: None,
                    name: None,
                    blame: vec![(Who::Interpreter, 2)],
                    found: p.moment,
                    raised: 0,
                    settled: false,
                });
            }
        }

        // Words that went back unexplained.
        if let Some((beats, names)) = p.quiet {
            self.names.extend(names.iter().map(|n| (*n, p.moment)));
            self.just.names.extend(names);
            self.add_clash(Clash {
                kind: ClashKind::Sidetalk,
                left: vec![Side::Took { moment: p.moment, by: Who::Interpreter, beats }],
                right: vec![Side::Nothing { moment: p.moment }],
                slot: None,
                a: None,
                b: None,
                name: names.first().copied(),
                blame: vec![(Who::Interpreter, if beats > 8 || !names.is_empty() { 2 } else { 1 })],
                found: p.moment,
                raised: 0,
                settled: false,
            });
        }

        let mut refused = false;
        for (i, t) in p.told.iter().enumerate() {
            let cite = Cite { moment: p.moment, piece: i as u8 };
            refused |= self.take(w, t, cite, true);
        }

        // Did that answer what was asked?
        let waiting = std::mem::take(&mut self.awaiting);
        for q in waiting {
            let slot = self.asked[q].slot.clone();
            let spoken = self.beliefs.iter().any(|b| b.claim.slot == slot && b.moment == p.moment)
                || self.told.iter().any(|s| s.claim.slot == slot && s.cite.moment == p.moment);
            if spoken {
                self.asked[q].answered = true;
                continue;
            }
            if refused {
                self.asked[q].refused = true;
                continue;
            }
            let times = self.asked[q].times;
            let right = if p.told.is_empty() {
                Side::Nothing { moment: p.moment }
            } else {
                Side::Heard(Cite { moment: p.moment, piece: 0 })
            };
            let mut blame = vec![(other, 1)];
            if times >= 2 {
                blame.push((Who::Interpreter, 1));
            }
            self.add_clash(Clash {
                kind: ClashKind::Astray,
                left: vec![Side::Asked(self.asked[q].cite)],
                right: vec![right],
                slot: Some(slot),
                a: None,
                b: None,
                name: None,
                blame,
                found: p.moment,
                raised: 0,
                settled: false,
            });
        }
    }

    /// Nobody said anything back.
    pub fn hear_silence(&mut self, moment: u32) {
        self.now = moment;
        self.just = Just::default();
        let other = self.who.other();
        for q in std::mem::take(&mut self.awaiting) {
            self.add_clash(Clash {
                kind: ClashKind::Astray,
                left: vec![Side::Asked(self.asked[q].cite)],
                right: vec![Side::Nothing { moment }],
                slot: Some(self.asked[q].slot.clone()),
                a: None,
                b: None,
                name: None,
                blame: vec![(other, 1)],
                found: moment,
                raised: 0,
                settled: false,
            });
        }
    }

    /// The interpreter answers them directly.
    pub fn hear_voice(&mut self, w: &World, moment: u32, t: &Live, about: Option<usize>) {
        self.now = moment;
        self.just = Just { voice: true, ..Just::default() };
        let cite = Cite { moment, piece: 0 };
        for &n in &t.names {
            self.just.names.push(n);
            if !self.explained.contains(&n) {
                self.explained.push(n);
            }
        }
        self.take(w, t, cite, false);
        for slot in &t.settles {
            self.settle(w, slot, moment);
        }
        let excuse = t.means.iter().find_map(|m| match m {
            LiveMeaning::Excuse(k) => Some(k.clone()),
            _ => None,
        });
        let mut worn = false;
        if let Some(k) = excuse {
            self.just.excuse = true;
            if let Some((_, old)) = self.excuses.iter().find(|(x, _)| *x == k) {
                worn = true;
                let old = *old;
                self.add_clash(Clash {
                    kind: ClashKind::Excuse,
                    left: vec![Side::Voice(old)],
                    right: vec![Side::Voice(cite)],
                    slot: None,
                    a: None,
                    b: None,
                    name: None,
                    blame: vec![(Who::Interpreter, 2)],
                    found: moment,
                    raised: 0,
                    settled: false,
                });
            }
            self.excuses.push((k, cite));
        }
        if let Some(c) = about {
            let c = &mut self.clashes[c];
            c.settled = true;
            if !worn {
                for (who, n) in &mut c.blame {
                    if *who == Who::Interpreter {
                        *n /= 2;
                    }
                }
            }
        }
    }

    /// The interpreter has just cleared this up. Whatever did not fit about it is dealt with,
    /// and what was believed against this last word on it is dropped, so that nobody is
    /// accused later of something they have already taken back.
    fn settle(&mut self, w: &World, slot: &Slot, moment: u32) {
        let now: Vec<Claim> = self
            .voice
            .iter()
            .filter(|s| s.cite.moment == moment && s.claim.slot == *slot)
            .map(|s| s.claim.clone())
            .collect();
        let taken_back = |c: &Claim| w.follows(c).iter().any(|x| now.iter().any(|n| w.clash(n, x)));
        self.beliefs.retain(|b| !taken_back(&b.claim));
        for c in self.clashes.iter_mut().filter(|c| c.kind == ClashKind::Facts) {
            c.settled |= c.slot.as_ref() == Some(slot) || [&c.a, &c.b].into_iter().flatten().any(taken_back);
        }
    }

    /// They hear their own words translated and can only follow names and length.
    pub fn echo(&mut self, e: &Echo) {
        self.now = e.moment;
        for &n in e.names {
            if !e.told_names.contains(&n) {
                self.add_clash(self.mine(ClashKind::MineName, e, Some(n), 1, true));
            }
        }
        for &n in e.told_names {
            if !e.names.contains(&n) {
                self.names.push((n, e.moment));
                let weight = if e.recent.contains(&n) { 1 } else { 2 };
                self.add_clash(self.mine(ClashKind::MineName, e, Some(n), weight, false));
            }
        }
        let off = too_short(e.beats, e.told_beats).max(too_long(e.beats, e.told_beats));
        if off > 0 {
            self.add_clash(self.mine(ClashKind::MineLength, e, None, off, false));
        }
    }

    fn mine(&self, kind: ClashKind, e: &Echo, name: Option<Atom>, weight: i32, dropped: bool) -> Clash {
        let (left, right) = match name {
            Some(n) if dropped => {
                (Side::Name { moment: e.said, name: n, by: self.who }, Side::NoName { moment: e.moment, name: n })
            }
            Some(n) => (
                Side::Name { moment: e.moment, name: n, by: Who::Interpreter },
                Side::NoName { moment: e.said, name: n },
            ),
            None => (
                Side::Took { moment: e.said, by: self.who, beats: e.beats },
                if e.told_beats == 0 {
                    Side::Nothing { moment: e.moment }
                } else {
                    Side::Took { moment: e.moment, by: Who::Interpreter, beats: e.told_beats }
                },
            ),
        };
        Clash {
            kind,
            left: vec![left],
            right: vec![right],
            slot: None,
            a: None,
            b: None,
            name,
            blame: vec![(Who::Interpreter, weight)],
            found: e.moment,
            raised: 0,
            settled: false,
        }
    }

    /// Overhear the interpreter talking to the other person in the other language.
    pub fn overhear(&mut self, moment: u32, names: &[Atom]) {
        self.now = moment;
        self.just = Just { names: names.to_vec(), ..Just::default() };
        self.names.extend(names.iter().map(|n| (*n, moment)));
    }

    /// Understand some words. Returns true if they refuse or dodge an answer.
    fn take(&mut self, w: &World, t: &Live, cite: Cite, through: bool) -> bool {
        let moment = cite.moment;
        let other = self.who.other();
        let side = if through { Side::Heard(cite) } else { Side::Voice(cite) };
        let mut refused = false;
        self.just.tones.push(t.tone);
        for m in &t.means {
            match m {
                LiveMeaning::Claim { claim, maybe } => {
                    self.just.claims.push(claim.clone());
                    let s = Statement { claim: claim.clone(), maybe: *maybe, cite };
                    if through {
                        self.told.push(s)
                    } else {
                        self.voice.push(s)
                    }
                    let mut sure = if through { 48 } else { 60 - 3 * self.suspects(Who::Interpreter).min(12) };
                    if through && self.suspects(Who::Interpreter) >= 7 {
                        sure -= 10;
                    }
                    if *maybe {
                        sure -= 22;
                    }
                    self.learn(w, claim.clone(), sure.max(5), vec![side.clone()], None, moment);
                }
                LiveMeaning::Ask(slot) => {
                    self.just.asks.push((slot.clone(), cite));
                    self.pending.push((slot.clone(), cite));
                }
                LiveMeaning::Said(claim) => {
                    // "You told me ..." Did I?
                    let mine = self.own.iter().any(|s| w.agrees(&s.claim, claim) || w.entails(&s.claim, claim));
                    if !mine {
                        let right = match self.own.iter().rev().find(|s| s.claim.slot == claim.slot) {
                            Some(s) => Side::Own(s.cite),
                            None => Side::Never(claim.slot.clone()),
                        };
                        let again = self.clashes.iter().any(|c| c.kind == ClashKind::Misquote);
                        let b = self.own.iter().rev().find(|s| s.claim.slot == claim.slot).map(|s| s.claim.clone());
                        self.add_clash(Clash {
                            kind: ClashKind::Misquote,
                            left: vec![side.clone()],
                            right: vec![right],
                            slot: Some(claim.slot.clone()),
                            a: Some(claim.clone()),
                            b,
                            name: None,
                            blame: vec![(Who::Interpreter, if again { 3 } else { 2 }), (other, 1)],
                            found: moment,
                            raised: 0,
                            settled: false,
                        });
                    }
                }
                LiveMeaning::Deny(claim) => {
                    if let Some(s) = self.told.iter().rev().find(|s| w.agrees(&s.claim, claim)) {
                        let left = Side::Heard(s.cite);
                        self.add_clash(Clash {
                            kind: ClashKind::Denial,
                            left: vec![left],
                            right: vec![side.clone()],
                            slot: Some(claim.slot.clone()),
                            a: Some(claim.clone()),
                            b: None,
                            name: None,
                            blame: vec![(Who::Interpreter, 3), (other, 1)],
                            found: moment,
                            raised: 0,
                            settled: false,
                        });
                    }
                }
                LiveMeaning::Act(a) => {
                    self.just.acts.push(*a);
                    refused |= matches!(a, Act::Refuse | Act::Dodge);
                    for (f, n) in stirred_by(*a) {
                        self.feel(*f, *n, moment);
                    }
                }
                LiveMeaning::Excuse(_) => {}
            }
        }
        match t.tone {
            Tone::Hard => self.feel(Feel::Fear, 1, moment),
            Tone::Gentle | Tone::Warm => self.feel(Feel::Fear, -1, moment),
            Tone::Mocking => self.feel(Feel::Anger, 1, moment),
            _ => {}
        }
        for (f, n) in &t.feels {
            self.feel(*f, *n, moment);
        }
        self.flags.extend(t.flags.iter().cloned());
        refused
    }

    /// Take in a claim, compare it with everything already believed, and follow
    /// the rules to whatever else must be so.
    pub fn learn(&mut self, w: &World, claim: Claim, sure: i32, from: Vec<Side>, rule: Option<usize>, moment: u32) {
        let mut queue = vec![(claim, sure, from, rule, 0u8)];
        while let Some((claim, mut sure, from, rule, depth)) = queue.pop() {
            // Said before, the same way: surer, but nothing new.
            if let Some(b) = self.beliefs.iter_mut().find(|b| b.claim == claim && b.rule.is_some() == rule.is_some()) {
                if rule.is_none() {
                    let paper = |v: &[Side]| v.iter().any(Side::paper);
                    let gain = if paper(&b.from) != paper(&from) { 15 } else { 6 };
                    b.sure = (b.sure.max(sure) + gain).min(97);
                    b.moment = moment;
                    // Best evidence first, so a quote shows the paper when there is one.
                    if paper(&from) && !paper(&b.from) {
                        b.from = from;
                    }
                }
                continue;
            }
            for i in 0..self.beliefs.len() {
                let old = &self.beliefs[i];
                if w.clash(&old.claim, &claim) {
                    let mut roots: Vec<Side> = old.from.iter().chain(&from).cloned().collect();
                    roots.sort();
                    roots.dedup();
                    let known = self.clashes.iter().any(|c| {
                        if c.kind != ClashKind::Facts {
                            return false;
                        }
                        let mut r: Vec<Side> = c.left.iter().chain(&c.right).cloned().collect();
                        r.sort();
                        r.dedup();
                        r == roots
                    });
                    let blame = self.blame_for(&old.from, &from, old.sure.min(sure) < 30);
                    if !known && roots.len() >= 2 {
                        self.clashes.push(Clash {
                            kind: ClashKind::Facts,
                            left: old.from.clone(),
                            right: from.clone(),
                            slot: Some(claim.slot.clone()),
                            a: Some(old.claim.clone()),
                            b: Some(claim.clone()),
                            name: None,
                            blame,
                            found: moment,
                            raised: 0,
                            settled: false,
                        });
                    }
                    let old = &mut self.beliefs[i];
                    if old.sure > sure + 12 {
                        sure -= 20;
                    } else if sure > old.sure + 12 {
                        old.sure -= 20;
                    } else {
                        sure -= 10;
                        old.sure -= 10;
                    }
                } else if w.agrees(&old.claim, &claim) && old.from != from {
                    let old = &mut self.beliefs[i];
                    old.sure = (old.sure + 8).min(97);
                    sure = (sure + 8).min(97);
                }
            }
            self.beliefs.push(Belief { claim: claim.clone(), sure: sure.max(1), from: from.clone(), rule, moment });
            if depth < 3 && sure >= 20 {
                let new = self.beliefs.len() - 1;
                for (r, rule) in w.rules.iter().enumerate() {
                    self.derive(w, r, rule, new, depth, &mut queue);
                }
            }
        }
    }

    /// Every way the rule applies that uses belief number `new`.
    fn derive(
        &self,
        w: &World,
        r: usize,
        rule: &Rule,
        new: usize,
        depth: u8,
        out: &mut Vec<(Claim, i32, Vec<Side>, Option<usize>, u8)>,
    ) {
        fn walk(
            m: &Mind,
            w: &World,
            rule: &Rule,
            new: usize,
            at: usize,
            bind: Bindings,
            used: &mut Vec<usize>,
            found: &mut Vec<(Bindings, Vec<usize>)>,
        ) {
            if at == rule.premises.len() {
                if used.contains(&new) && rule.guards.iter().all(|g| w.guard_ok(g, &bind)) {
                    found.push((bind, used.clone()));
                }
                return;
            }
            for i in 0..m.beliefs.len() {
                if m.beliefs[i].sure < 20 {
                    continue;
                }
                let mut b = bind;
                if w.match_claim(&rule.premises[at], &m.beliefs[i].claim, &mut b) {
                    used.push(i);
                    walk(m, w, rule, new, at + 1, b, used, found);
                    used.pop();
                }
            }
        }
        let mut found = Vec::new();
        walk(self, w, rule, new, 0, [None; VARS], &mut Vec::new(), &mut found);
        for (bind, used) in found {
            if let Some(claim) = w.fill(&rule.then, &bind) {
                // A conclusion drawn from two things that clash proves nothing.
                let torn = used
                    .iter()
                    .enumerate()
                    .any(|(k, i)| used[..k].iter().any(|j| w.clash(&self.beliefs[*i].claim, &self.beliefs[*j].claim)));
                if torn {
                    continue;
                }
                let sure = used.iter().map(|i| self.beliefs[*i].sure).min().unwrap_or(0) - 4;
                let mut from: Vec<Side> = used.iter().flat_map(|i| self.beliefs[*i].from.iter().cloned()).collect();
                from.sort();
                from.dedup();
                out.push((claim, sure, from, Some(r), depth + 1));
            }
        }
    }

    /// Two things that cannot both be so. Whose fault does that look like?
    fn blame_for(&self, a: &[Side], b: &[Side], faint: bool) -> Vec<(Who, i32)> {
        let other = self.who.other();
        let voice = |s: &[Side]| s.iter().any(|x| matches!(x, Side::Voice(_)));
        let heard = |s: &[Side]| s.iter().any(|x| matches!(x, Side::Heard(_)));
        let mut blame = Vec::new();
        if voice(a) || voice(b) {
            blame.push((Who::Interpreter, if voice(a) && voice(b) { 4 } else { 3 }));
        } else if self.who == Who::Inspector {
            match (heard(a), heard(b)) {
                (true, true) => blame.extend([(other, 2), (Who::Interpreter, 1)]),
                (false, false) => {}
                _ => blame.extend([(other, 3), (Who::Interpreter, 1)]),
            }
        } else if heard(a) || heard(b) {
            blame.push((other, 2));
        }
        if faint {
            for (_, n) in &mut blame {
                *n = (*n - 1).max(0);
            }
        }
        blame.retain(|(_, n)| *n > 0);
        blame
    }
}

fn stirred_by(a: Act) -> &'static [(Feel, i32)] {
    match a {
        Act::Threat => &[(Feel::Fear, 2), (Feel::Respect, -1)],
        Act::Offer => &[(Feel::Hope, 1)],
        Act::Thanks => &[(Feel::Respect, 1)],
        Act::Insult => &[(Feel::Anger, 2), (Feel::Respect, -1)],
        Act::Refuse => &[(Feel::Anger, 1)],
        Act::Coach => &[(Feel::Trust, 1)],
        Act::Warn => &[(Feel::Fear, 1)],
        Act::Comfort => &[(Feel::Fear, -1), (Feel::Hope, 1)],
        Act::Greet => &[(Feel::Respect, 1)],
        Act::Accept => &[(Feel::Respect, 1)],
        Act::Apology => &[(Feel::Anger, -1), (Feel::Respect, 1)],
        Act::Plead | Act::Dodge => &[],
    }
}
