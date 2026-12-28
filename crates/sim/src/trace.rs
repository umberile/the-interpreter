//! Puts causes into words: what conflicted, when it was said or read, and how
//! the person came to know it.

use crate::mind::*;
use crate::night::*;
use crate::script::*;
use crate::world::*;

/// One side of a conflict, ready to be shown.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Card {
    /// "You told her", "She read", "Everyone heard".
    pub how: String,
    pub words: String,
    pub clock: Option<i32>,
    /// Where to find it in the notebook.
    pub moment: Option<u32>,
    pub taped: bool,
}

pub fn clock_text(t: i32) -> String {
    format!("{}.{:02}", (t / 60) % 24, t % 60)
}

/// Syllables turned into seconds, for "about nine seconds".
pub fn seconds(beats: u32) -> u32 {
    (beats + 2) / 5
}

pub struct People {
    /// "the inspector", "her", "she"
    pub inspector: (&'static str, &'static str, &'static str),
    pub prisoner: (&'static str, &'static str, &'static str),
}

pub const PEOPLE: People =
    People { inspector: ("the inspector", "her", "She"), prisoner: ("the prisoner", "him", "He") };

fn person(w: Who) -> (&'static str, &'static str, &'static str) {
    match w {
        Who::Inspector => PEOPLE.inspector,
        Who::Prisoner => PEOPLE.prisoner,
        Who::Interpreter => ("you", "you", "You"),
    }
}

impl Night {
    /// Describe one side of a clash in the mind of `who`.
    pub fn card(&self, who: Who, s: &Side) -> Card {
        let (_, them, they) = person(who);
        let (_, _, other) = person(who.other());
        let at = s.moment().and_then(|m| self.moments.get(m as usize));
        let text = |c: &Cite| self.words(*c).map(|l| l.words.clone()).unwrap_or_default();
        let name = |a: &Atom| self.script().world.info(*a).display.clone();
        let secs = |b: u32| match seconds(b) {
            0 | 1 => "about a second".to_string(),
            n => format!("about {n} seconds"),
        };
        let (how, words) = match s {
            Side::Heard(c) => (format!("You told {them} {} said", other.to_lowercase()), text(c)),
            Side::Own(c) => (format!("{they} said"), text(c)),
            Side::Voice(c) => (format!("You told {them} yourself"), text(c)),
            Side::Item { item, excerpt } => {
                let i = &self.script().items[*item];
                let how = match i.how {
                    How::Paper => format!("{they} read, in {}", i.title),
                    How::Picture => format!("{they} saw, in {}", i.title),
                    How::Memory => format!("{they} was there"),
                };
                (how, i.excerpts[*excerpt].words.clone())
            }
            Side::Name { name: n, by, .. } => (format!("Everyone heard {} say", person(*by).1), name(n)),
            Side::NoName { name: n, .. } => ("Nobody accounted for the name".to_string(), name(n)),
            Side::Took { by, beats, .. } => {
                let (_, _, p) = person(*by);
                (format!("{p} spoke for"), secs(*beats))
            }
            Side::Looked { show, .. } => (
                format!("{they} could see"),
                match show {
                    Show::Weeping => "tears",
                    Show::Laughing => "laughter",
                    Show::Nodding => "a nod",
                    Show::Headshake => "a shaken head",
                    Show::Trembling => "shaking hands",
                    Show::Anger => "anger",
                    Show::Pointing => "a pointing finger",
                }
                .to_string(),
            ),
            Side::Asked(c) => (format!("{they} asked"), text(c)),
            Side::Never(slot) => {
                (format!("{they} never said a word about"), self.script().world.gloss(slot))
            }
            Side::Nothing { .. } => ("What you passed on".to_string(), "nothing".to_string()),
        };
        Card {
            how,
            words,
            clock: at.map(|m| m.clock),
            moment: s.moment(),
            taped: at.is_some_and(|m| m.taped),
        }
    }

    /// Both sides of a clash.
    pub fn cards(&self, who: Who, c: &Clash) -> (Vec<Card>, Vec<Card>) {
        (c.left.iter().map(|s| self.card(who, s)).collect(), c.right.iter().map(|s| self.card(who, s)).collect())
    }

    /// Check that an accusation could honestly have been made: it names at least
    /// two things, all of them reached this person through eyes or ears, and all
    /// of them happened before it was said.
    pub fn accusation_is_sound(&self, a: &Accusation) -> Result<(), String> {
        let c = &a.clash;
        if c.left.is_empty() || c.right.is_empty() {
            return Err("an accusation with only one side".into());
        }
        if c.blame_on(Who::Interpreter) == 0 {
            return Err("the interpreter is accused over something that does not point at them".into());
        }
        for s in c.left.iter().chain(&c.right) {
            self.side_is_sound(a.by, s, a.moment)?;
        }
        Ok(())
    }

    pub fn side_is_sound(&self, who: Who, s: &Side, before: u32) -> Result<(), String> {
        if let Some(m) = s.moment() {
            if m >= before {
                return Err(format!("{s:?} had not happened yet"));
            }
        }
        let what = |c: &Cite| self.moments.get(c.moment as usize).map(|m| &m.what);
        let ok = match s {
            Side::Heard(c) => {
                matches!(what(c), Some(Event::Told { to, pieces, .. }) if *to == who && (c.piece as usize) < pieces.len())
            }
            Side::Own(c) | Side::Asked(c) => {
                matches!(what(c), Some(Event::Said { by, pieces, .. }) if *by == who && (c.piece as usize) < pieces.len())
            }
            Side::Voice(c) => matches!(what(c), Some(Event::Voice { to, .. }) if *to == who),
            Side::Item { item, excerpt } => {
                self.mind(who).seen.contains(item)
                    && self.script().items.get(*item).is_some_and(|i| *excerpt < i.excerpts.len())
            }
            Side::Name { moment, name, .. } => {
                self.words_at(*moment).iter().any(|l| l.names.contains(name))
            }
            Side::NoName { moment, name } => !self.words_at(*moment).iter().any(|l| l.names.contains(name)),
            Side::Took { moment, beats, .. } => {
                let quiet = match &self.moments[*moment as usize].what {
                    Event::Told { quiet: Some(q), .. } => q.beats == *beats,
                    _ => false,
                };
                quiet || self.words_at(*moment).iter().map(|l| l.beats).sum::<u32>() == *beats
            }
            Side::Looked { moment, show } => self.words_at(*moment).iter().any(|l| l.shows.contains(show)),
            Side::Never(slot) => !self.mind(who).own.iter().any(|x| x.claim.slot == *slot && x.cite.moment < before),
            Side::Nothing { .. } => true,
        };
        if ok { Ok(()) } else { Err(format!("{} could not know {s:?}", who.name())) }
    }

    fn words_at(&self, moment: u32) -> Vec<&Live> {
        match self.moments.get(moment as usize).map(|m| &m.what) {
            Some(Event::Said { pieces, .. }) | Some(Event::Told { pieces, .. }) => pieces.iter().collect(),
            Some(Event::Voice { words, .. }) => vec![words],
            _ => vec![],
        }
    }
}
