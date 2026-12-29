//! The shape of what is written by hand: lines, pieces, conditions, papers,
//! behaviour and endings. `parse.rs` turns the content files into these.

use crate::world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Tone {
    Plain,
    Gentle,
    Cold,
    Hard,
    Pleading,
    Bitter,
    Warm,
    Afraid,
    Mocking,
    Formal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Show {
    Weeping,
    Laughing,
    Nodding,
    Headshake,
    Trembling,
    Anger,
    Pointing,
}

/// A move that is not a fact.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Act {
    Threat,
    Offer,
    Thanks,
    Insult,
    Refuse,
    Plead,
    Coach,
    Warn,
    Comfort,
    Greet,
    Dodge,
    Accept,
    Apology,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Feel {
    /// Towards the interpreter.
    Trust,
    Fear,
    Anger,
    Hope,
    Grief,
    /// Towards the person across the table.
    Respect,
    Tired,
}

pub const TONES: &[(&str, Tone)] = &[
    ("plain", Tone::Plain),
    ("gentle", Tone::Gentle),
    ("cold", Tone::Cold),
    ("hard", Tone::Hard),
    ("pleading", Tone::Pleading),
    ("bitter", Tone::Bitter),
    ("warm", Tone::Warm),
    ("afraid", Tone::Afraid),
    ("mocking", Tone::Mocking),
    ("formal", Tone::Formal),
];
pub const SHOWS: &[(&str, Show)] = &[
    ("weeping", Show::Weeping),
    ("laughing", Show::Laughing),
    ("nodding", Show::Nodding),
    ("headshake", Show::Headshake),
    ("trembling", Show::Trembling),
    ("anger", Show::Anger),
    ("pointing", Show::Pointing),
];
pub const ACTS: &[(&str, Act)] = &[
    ("threat", Act::Threat),
    ("offer", Act::Offer),
    ("thanks", Act::Thanks),
    ("insult", Act::Insult),
    ("refuse", Act::Refuse),
    ("plead", Act::Plead),
    ("coach", Act::Coach),
    ("warn", Act::Warn),
    ("comfort", Act::Comfort),
    ("greet", Act::Greet),
    ("dodge", Act::Dodge),
    ("accept", Act::Accept),
    ("apology", Act::Apology),
];
/// Everything `does` may say: the table under "Behaviour" in docs/CONTENT.md. `interp_acting` plays them.
#[rustfmt::skip]
pub const GESTURES: &[&str] = &[
    // with paper
    "note", "reread", "folder", "slide", "fold", "pencil_down", "tap", "count",
    // eyes
    "glance", "stare", "watch_mouth", "look_across", "look_down", "look_window", "look_tape", "look_paper",
    // body
    "lean_in", "lean_back", "sit_up", "shift", "freeze", "shrug", "nod", "shake_head", "wince", "whisper",
    // hands
    "hide_hands", "open_hands", "point", "rub_knee", "touch_chin", "rub_eyes", "cover_face", "glasses", "warm_hands",
    "push_away",
    // table
    "drink", "eat", "kettle", "pour", "tape",
    // feeling
    "smile", "laugh", "weep", "anger", "sigh",
];
pub const FEELS: &[(&str, Feel)] = &[
    ("trust", Feel::Trust),
    ("fear", Feel::Fear),
    ("anger", Feel::Anger),
    ("hope", Feel::Hope),
    ("grief", Feel::Grief),
    ("respect", Feel::Respect),
    ("tired", Feel::Tired),
];

pub fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}
pub fn label<T: PartialEq>(table: &[(&'static str, T)], v: &T) -> &'static str {
    table.iter().find(|(_, x)| x == v).map(|(k, _)| *k).unwrap_or("?")
}

/// Something quoted from the night so far, filled in when the line is spoken.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Quote {
    /// The two sides of the clash the line is about.
    A,
    B,
    /// Whichever side came through the interpreter, was written down, or was
    /// said by the interpreter for themselves.
    Heard,
    Paper,
    Voice,
    /// What the speaker said last time about the slot in question.
    Own,
    /// What the listener was told last time about that slot.
    Told,
    /// The question that got no answer.
    Asked,
}

pub const QUOTES: &[(&str, Quote)] = &[
    ("a", Quote::A),
    ("b", Quote::B),
    ("heard", Quote::Heard),
    ("paper", Quote::Paper),
    ("voice", Quote::Voice),
    ("own", Quote::Own),
    ("told", Quote::Told),
    ("asked", Quote::Asked),
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum What {
    Is(Claim),
    Quoted(Quote),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Meaning {
    Claim {
        what: What,
        maybe: bool,
    },
    /// Wants this slot answered.
    Ask(Slot),
    AskAgain(Quote),
    /// "You told me that ..." (about the listener).
    Said(What),
    /// "I never said that ..." (about the speaker).
    Deny(What),
    Act(Act),
    /// The interpreter explaining a mistake.
    Excuse(String),
}

/// One way of saying one piece, with its meaning.
#[derive(Clone, Debug)]
pub struct Text {
    pub words: String,
    pub means: Vec<Meaning>,
    pub tone: Tone,
    pub shows: Vec<Show>,
    pub feels: Vec<(Feel, i32)>,
    /// Plainly a yes or a no, which a nod or a shaken head can contradict.
    pub yes: Option<bool>,
    /// The writer knows this is untrue and the speaker does too.
    pub lie: bool,
    /// Untrue, but the speaker believes it.
    pub mistaken: bool,
    /// For the interpreter's own answers: the straight one.
    pub honest: bool,
    /// Remembered by the listener as something that happened.
    pub flags: Vec<String>,
    /// For the interpreter's own answers: questions this clears up for good.
    pub settles: Vec<Slot>,
    pub at: usize,
}

#[derive(Clone, Debug)]
pub struct Piece {
    /// Nothing for an opening: a gap where the player may add something.
    pub text: Option<Text>,
    pub soft: Option<Text>,
    pub sharp: Option<Text>,
    pub alts: Vec<Text>,
    pub at: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum ClashKind {
    /// Two things that cannot both be so.
    Facts,
    /// A name was said and not accounted for.
    Name,
    /// The interpreter used a name nobody said.
    Added,
    /// The translation was much shorter than what was said.
    Short,
    Long,
    /// What it looked like did not fit what came out.
    Look,
    /// The question asked was not the question answered.
    Astray,
    /// "You told me ..." about something never said.
    Misquote,
    /// "I never said that", when it was heard.
    Denial,
    /// The speaker's own words came out wrong: their name was dropped or added,
    /// or the length was off.
    MineName,
    MineLength,
    /// Words passed between the interpreter and the other person and nobody explained them.
    Sidetalk,
    /// The same excuse twice.
    Excuse,
}

pub const CLASHES: &[(&str, ClashKind)] = &[
    ("facts", ClashKind::Facts),
    ("name", ClashKind::Name),
    ("added", ClashKind::Added),
    ("short", ClashKind::Short),
    ("long", ClashKind::Long),
    ("look", ClashKind::Look),
    ("astray", ClashKind::Astray),
    ("misquote", ClashKind::Misquote),
    ("denial", ClashKind::Denial),
    ("mine_name", ClashKind::MineName),
    ("mine_length", ClashKind::MineLength),
    ("sidetalk", ClashKind::Sidetalk),
    ("excuse", ClashKind::Excuse),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmp {
    AtLeast,
    AtMost,
    Above,
    Below,
    Exactly,
}

impl Cmp {
    pub fn holds(self, a: i32, b: i32) -> bool {
        match self {
            Cmp::AtLeast => a >= b,
            Cmp::AtMost => a <= b,
            Cmp::Above => a > b,
            Cmp::Below => a < b,
            Cmp::Exactly => a == b,
        }
    }
}

/// Which unresolved clashes a line or condition is about.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ClashFilter {
    pub kinds: Vec<ClashKind>,
    /// About one of these. A pattern with a value wants one of the two sides to say so.
    pub slots: Vec<Pattern>,
    /// And about none of these, whatever else there is.
    pub except: Vec<Pattern>,
    pub name: Option<Atom>,
    /// Only clashes that make them doubt this person.
    pub about: Option<Who>,
    /// Only clashes noticed in what was just heard.
    pub fresh: bool,
    /// Only clashes where one side was read or seen rather than heard.
    pub paper: Option<bool>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cond {
    Not(Box<Cond>),
    Any(Vec<Cond>),
    /// Look into a particular head. Only endings may do this.
    In(Who, Box<Cond>),
    Knows(Pattern),
    Believes(Pattern, i32),
    /// The other person has said this, as far as this one heard.
    Told(Pattern),
    /// This person has said this themselves, in their own words.
    Said(Pattern),
    /// The last thing they heard about this, from either mouth, was this.
    Latest(Pattern),
    Clash(ClashFilter),
    Asked(Pattern, Cmp, i32),
    Unanswered(Option<Pattern>),
    HeardName(Atom),
    LineSaid(String, usize),
    Feels(Feel, Cmp, i32),
    Suspects(Who, Cmp, i32),
    Turn(Cmp, i32),
    Clock(Cmp, i32),
    Tape(bool),
    Remembers(String),
    Seen(String, usize),
    JustClaim(Pattern),
    JustAct(Act),
    JustName(Option<Atom>),
    JustAsked(Option<Pattern>),
    /// Some of what was just heard was put like this.
    JustTone(Tone),
    /// The last thing heard was the interpreter's own voice.
    JustVoice,
    /// It was, and it was an excuse.
    JustExcuse,
    /// It was, and it answered an accusation.
    JustAccused,
    Accused(Cmp, i32),
    /// Lines in a row, up to now, of which the interpreter passed on nothing at all.
    Mute(Cmp, i32),
    /// Lines so far of which the interpreter passed on anything at all.
    Passed(Cmp, i32),
    WantOpen(String, usize),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trigger {
    /// Speaks about one unresolved clash. `{a}` and `{b}` are its two sides.
    Clash(ClashFilter),
    /// Speaks about a question that got no answer.
    Unanswered(Option<Pattern>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Effect {
    Tape(bool),
    /// Put a paper or picture on the table where all can see it.
    ShowItem(String, usize),
    Remember(String),
    Feel(Feel, i32),
    /// Turns their back on the table, or back to it. In between they say nothing and show nothing.
    Turn {
        away: bool,
    },
    /// The inspector ends the night.
    End,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub id: String,
    pub by: Who,
    /// Interpreter when the words are meant for the player.
    pub to: Who,
    pub on: Option<Trigger>,
    pub when: Vec<Cond>,
    pub serves: Vec<(String, usize)>,
    /// Slots this line answers. Empty pattern list and `answers_any` for generic replies.
    pub answers: Vec<Pattern>,
    pub answers_any: bool,
    pub urgent: bool,
    pub idle: bool,
    /// May be said again (each clash or question still only gets it once).
    pub again: bool,
    /// An accusation of the interpreter. Must be about a clash.
    pub accuses: bool,
    /// The speaker keeps the floor.
    pub keeps_floor: bool,
    pub rank: i32,
    pub pieces: Vec<Piece>,
    /// Things the player may say under their breath to the speaker.
    pub quiet: Vec<Text>,
    /// Answers the player may give when the line is meant for them.
    pub replies: Vec<Text>,
    pub then: Vec<Effect>,
    pub at: usize,
}

#[derive(Clone, Debug)]
pub struct Want {
    pub id: String,
    pub who: Who,
    pub strength: i32,
    /// Satisfied once this is known without an unresolved clash.
    pub learn: Option<Pattern>,
    pub until: Vec<Cond>,
    pub more: Vec<(i32, Cond)>,
    pub at: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Paper,
    Picture,
    Memory,
}

/// A paper, a picture, or what somebody already carries in their head.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub from: String,
    pub how: How,
    pub known: Vec<Who>,
    pub sure: i32,
    pub excerpts: Vec<Text>,
    /// Contradicts the true story on purpose.
    pub wrong: bool,
    pub at: usize,
}

#[derive(Clone, Debug)]
pub struct Beat {
    pub id: String,
    pub who: Who,
    pub on: Option<ClashFilter>,
    pub when: Vec<Cond>,
    /// Which gesture the figure plays.
    pub does: String,
    pub texts: Vec<String>,
    /// This is one more way of playing an earlier beat, with a gesture of its own. The earlier one
    /// decides when, and they take turns.
    pub of: Option<usize>,
    pub then: Vec<Effect>,
    pub every: u32,
    pub at: usize,
}

#[derive(Clone, Debug)]
pub struct Para {
    pub words: String,
    pub only: Vec<Cond>,
    /// Of the paragraphs with the same group only the first that applies is shown.
    pub group: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Ending {
    pub id: String,
    pub title: String,
    pub rank: i32,
    pub when: Vec<Cond>,
    pub paras: Vec<Para>,
    pub at: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Script {
    pub world: World,
    pub title: String,
    pub start_clock: i32,
    pub intro: Vec<String>,
    pub wants: Vec<Want>,
    pub items: Vec<Item>,
    pub lines: Vec<Line>,
    pub beats: Vec<Beat>,
    pub endings: Vec<Ending>,
    /// Which file and line a source position is.
    pub files: Vec<(String, usize)>,
}

impl Script {
    /// `at` counts lines through all files put together. Give back "file:line".
    pub fn place(&self, at: usize) -> String {
        let mut start = 0;
        for (name, len) in &self.files {
            if at < start + len {
                return format!("{name}:{}", at - start + 1);
            }
            start += len;
        }
        format!("line {at}")
    }
    pub fn line(&self, id: &str) -> Option<usize> {
        self.lines.iter().position(|l| l.id == id)
    }
}

impl Text {
    pub fn plain(words: &str, at: usize) -> Text {
        Text {
            words: words.to_string(),
            means: Vec::new(),
            tone: Tone::Plain,
            shows: Vec::new(),
            feels: Vec::new(),
            yes: None,
            lie: false,
            mistaken: false,
            honest: false,
            flags: Vec::new(),
            settles: Vec::new(),
            at,
        }
    }
}
