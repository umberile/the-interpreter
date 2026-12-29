//! Reads the content files. Every problem is collected with its file and line,
//! so a writer sees all of them at once.

use crate::script::*;
use crate::world::*;

#[derive(Clone, Debug)]
pub struct Problem {
    pub place: String,
    pub what: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.place, self.what)
    }
}

type Res<T> = Result<T, String>;

struct Cursor<'a> {
    s: &'a str,
}

impl<'a> Cursor<'a> {
    fn new(s: &'a str) -> Self {
        Cursor { s: s.trim() }
    }
    fn skip(&mut self) {
        self.s = self.s.trim_start();
    }
    fn end(&mut self) -> bool {
        self.skip();
        self.s.is_empty()
    }
    fn eat(&mut self, t: &str) -> bool {
        self.skip();
        if let Some(r) = self.s.strip_prefix(t) {
            self.s = r;
            true
        } else {
            false
        }
    }
    /// Eat a whole word, not the start of a longer one.
    fn word_is(&mut self, w: &str) -> bool {
        self.skip();
        if let Some(r) = self.s.strip_prefix(w) {
            if !r.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                self.s = r;
                return true;
            }
        }
        false
    }
    fn word(&mut self) -> Res<&'a str> {
        self.skip();
        let n = self.s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(self.s.len());
        if n == 0 {
            return Err(format!("expected a word at \"{}\"", self.s));
        }
        let (w, r) = self.s.split_at(n);
        self.s = r;
        Ok(w)
    }
    fn id(&mut self) -> Res<&'a str> {
        self.skip();
        let n = self.s.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).unwrap_or(self.s.len());
        if n == 0 {
            return Err(format!("expected a name at \"{}\"", self.s));
        }
        let (w, r) = self.s.split_at(n);
        self.s = r;
        Ok(w)
    }
    fn number(&mut self) -> Res<i32> {
        self.skip();
        let neg = self.eat("-");
        let plus = !neg && self.eat("+");
        let _ = plus;
        self.skip();
        let n = self.s.find(|c: char| !c.is_ascii_digit()).unwrap_or(self.s.len());
        let (w, r) = self.s.split_at(n);
        let v: i32 = w.parse().map_err(|_| format!("expected a number at \"{}\"", self.s))?;
        self.s = r;
        Ok(if neg { -v } else { v })
    }
    /// 7, or 22:40 as minutes, with the small hours counted past midnight.
    fn quantity(&mut self) -> Res<i32> {
        let h = self.number()?;
        if self.s.starts_with(':') {
            self.s = &self.s[1..];
            let m = self.number()?;
            if !(0..24).contains(&h) || !(0..60).contains(&m) {
                return Err(format!("{h}:{m:02} is not a time"));
            }
            let t = h * 60 + m;
            return Ok(if h < 12 { t + 24 * 60 } else { t });
        }
        Ok(h)
    }
    fn cmp(&mut self) -> Res<Cmp> {
        self.skip();
        for (t, c) in
            [(">=", Cmp::AtLeast), ("<=", Cmp::AtMost), (">", Cmp::Above), ("<", Cmp::Below), ("=", Cmp::Exactly)]
        {
            if self.eat(t) {
                return Ok(c);
            }
        }
        Err(format!("expected a comparison at \"{}\"", self.s))
    }
    fn finish(&mut self) -> Res<()> {
        if self.end() { Ok(()) } else { Err(format!("did not understand \"{}\"", self.s)) }
    }
}

fn is_digit_start(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit())
}

impl World {
    fn term(&self, c: &mut Cursor, vars: &mut Vec<String>) -> Res<Term> {
        c.skip();
        if c.s.starts_with('_') && !c.s[1..].starts_with(|c: char| c.is_alphanumeric()) {
            c.s = &c.s[1..];
            return Ok(Term::Any);
        }
        if c.eat("?") {
            let name = c.word()?;
            let i = vars.iter().position(|v| v == name).unwrap_or_else(|| {
                vars.push(name.to_string());
                vars.len() - 1
            });
            if i >= VARS {
                return Err("too many variables in one rule".into());
            }
            return Ok(Term::Var(i as u8));
        }
        if is_digit_start(c.s) {
            let a = c.quantity()?;
            if c.eat("..") {
                let b = c.quantity()?;
                if b < a {
                    return Err("the range runs backwards".into());
                }
                return Ok(Term::Is(Value::Range(a, b)));
            }
            return Ok(Term::Is(Value::Num(a)));
        }
        let w = c.word()?;
        self.atom(w).map(|a| Term::Is(Value::Atom(a))).ok_or_else(|| format!("nothing is called \"{w}\""))
    }

    fn pattern_at(&self, c: &mut Cursor, vars: &mut Vec<String>, bare_means_yes: bool) -> Res<Pattern> {
        let mut not = c.word_is("not");
        let name = c.word()?;
        let rel = self.rel(name).ok_or_else(|| format!("no relation is called \"{name}\""))?;
        let mut args = Vec::new();
        if !c.eat("(") {
            return Err(format!("expected ( after {name}"));
        }
        while !c.eat(")") {
            args.push(self.term(c, vars)?);
            c.eat(",");
            if c.end() {
                return Err(format!("missing ) after {name}(..."));
            }
        }
        let want = self.rel_info(rel).arity;
        if args.len() != want {
            return Err(format!("{name} takes {want} things, not {}", args.len()));
        }
        c.skip();
        let mut value = if c.s.starts_with('=') {
            c.eat("=");
            self.term(c, vars)?
        } else if bare_means_yes {
            Term::Is(Value::Atom(self.atom("yes").ok_or("the world has no \"yes\"")?))
        } else {
            Term::Any
        };
        // "not alive(x)" is the same fact as "alive(x) = no".
        if not {
            let yes = self.atom("yes").map(|a| Term::Is(Value::Atom(a)));
            let no = self.atom("no").map(|a| Term::Is(Value::Atom(a)));
            if yes.is_some() && Some(value) == yes && no.is_some() {
                value = no.unwrap();
                not = false;
            } else if no.is_some() && Some(value) == no && yes.is_some() {
                value = yes.unwrap();
                not = false;
            }
        }
        Ok(Pattern { rel, args, value, not })
    }

    pub fn parse_pattern(&self, s: &str) -> Res<Pattern> {
        let mut c = Cursor::new(s);
        let p = self.pattern_at(&mut c, &mut Vec::new(), false)?;
        c.finish()?;
        Ok(p)
    }

    pub fn parse_claim(&self, s: &str) -> Res<Claim> {
        let mut c = Cursor::new(s);
        let p = self.claim_at(&mut c)?;
        c.finish()?;
        Ok(p)
    }

    fn claim_at(&self, c: &mut Cursor) -> Res<Claim> {
        let p = self.pattern_at(c, &mut Vec::new(), true)?;
        self.fill(&p, &[None; VARS]).ok_or_else(|| "a claim cannot have holes in it".into())
    }

    fn slot_at(&self, c: &mut Cursor) -> Res<Slot> {
        let p = self.pattern_at(c, &mut Vec::new(), false)?;
        let mut args = Vec::new();
        for a in &p.args {
            match a {
                Term::Is(Value::Atom(a)) => args.push(*a),
                _ => return Err("a question cannot have holes in it".into()),
            }
        }
        Ok(Slot { rel: p.rel, args })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Slotted {
    None,
    Text,
    Soft,
    Sharp,
    Alt,
    Quiet,
    Reply,
    Excerpt,
}

enum Block {
    None,
    Night,
    Want(Want),
    Item(Item),
    Line(Line),
    Beat(Beat),
    Ending(Ending),
    /// Paragraphs that several endings use.
    Shared(Ending),
}

pub struct Parser {
    script: Script,
    problems: Vec<Problem>,
    block: Block,
    last: Slotted,
    at: usize,
    shared: Vec<(String, Vec<Para>)>,
}

const TOP: &[&str] = &[
    "person", "place", "thing", "time", "atom", "relation", "rule", "truth", "night", "want", "paper", "picture",
    "memory", "line", "beat", "ending", "shared",
];

/// Parse a whole set of content files. Returns everything that could be read,
/// and every problem found.
pub fn parse(files: &[(&str, &str)]) -> (Script, Vec<Problem>) {
    let mut p = Parser {
        script: Script::default(),
        problems: Vec::new(),
        block: Block::None,
        last: Slotted::None,
        at: 0,
        shared: Vec::new(),
    };
    p.script.start_clock = 22 * 60;
    for (name, src) in files {
        let count = src.lines().count();
        p.script.files.push((name.to_string(), count));
        for raw in src.lines() {
            let line = raw.trim();
            if !line.is_empty() && !line.starts_with('#') {
                if let Err(e) = p.read(line) {
                    let place = p.script.place(p.at);
                    p.problems.push(Problem { place, what: e });
                }
            }
            p.at += 1;
        }
        p.close();
    }
    p.link();
    (p.script, p.problems)
}

fn split_first(s: &str) -> (&str, &str) {
    match s.find(char::is_whitespace) {
        Some(i) => (&s[..i], s[i..].trim()),
        None => (s, ""),
    }
}

/// `key "Shown Name" rest`
fn quoted(s: &str) -> Res<(&str, &str)> {
    let s = s.trim();
    let r = s.strip_prefix('"').ok_or_else(|| format!("expected a \"quoted name\" at {s}"))?;
    let e = r.find('"').ok_or("missing closing quote")?;
    Ok((&r[..e], r[e + 1..].trim()))
}

impl Parser {
    fn close(&mut self) {
        self.last = Slotted::None;
        match std::mem::replace(&mut self.block, Block::None) {
            Block::None | Block::Night => {}
            Block::Want(w) => self.script.wants.push(w),
            Block::Item(i) => self.script.items.push(i),
            Block::Line(l) => self.script.lines.push(l),
            Block::Beat(b) => self.script.beats.push(b),
            Block::Ending(e) => self.script.endings.push(e),
            Block::Shared(mut e) => {
                e.paras.iter_mut().for_each(|p| p.group = Some(e.id.clone()));
                self.shared.push((e.id, e.paras));
            }
        }
    }

    fn read(&mut self, line: &str) -> Res<()> {
        let (key, rest) = split_first(line);
        if TOP.contains(&key) {
            self.close();
            return self.top(key, rest);
        }
        let mut block = std::mem::replace(&mut self.block, Block::None);
        let r = match &mut block {
            Block::None => Err(format!("\"{key}\" does not belong here")),
            Block::Night => self.night(key, rest, line),
            Block::Want(w) => self.want(w, key, rest),
            Block::Item(i) => self.item(i, key, rest, line),
            Block::Line(l) => self.line(l, key, rest, line),
            Block::Beat(b) => self.beat(b, key, rest),
            Block::Ending(e) => self.ending(e, key, rest),
            Block::Shared(e) if matches!(key, "para" | "only") => self.ending(e, key, rest),
            Block::Shared(_) => Err(format!("shared paragraphs have no \"{key}\"")),
        };
        self.block = block;
        r
    }

    fn top(&mut self, key: &str, rest: &str) -> Res<()> {
        let at = self.at;
        match key {
            "person" | "place" | "thing" | "time" | "atom" => {
                let (id, rest) = split_first(rest);
                if self.script.world.atom(id).is_some() {
                    return Err(format!("\"{id}\" is declared twice"));
                }
                let (display, mut rest) = if rest.starts_with('"') {
                    let (d, r) = quoted(rest)?;
                    (d.to_string(), r)
                } else {
                    (id.replace('_', " "), rest)
                };
                let kind = match key {
                    "person" => Kind::Person,
                    "place" => Kind::Place,
                    "thing" => Kind::Thing,
                    "time" => Kind::Time,
                    _ => Kind::Plain,
                };
                // Only people and places have names that carry. "Monday" does not.
                let proper =
                    matches!(kind, Kind::Person | Kind::Place) && display.starts_with(|c: char| c.is_uppercase());
                let mut names = Vec::new();
                if proper {
                    names.push(display.clone());
                }
                let mut parent = None;
                while !rest.is_empty() {
                    if let Some(r) = rest.strip_prefix("in ") {
                        let (p, r) = split_first(r);
                        parent = Some(self.script.world.atom(p).ok_or_else(|| format!("nothing is called \"{p}\""))?);
                        rest = r;
                    } else if let Some(r) = rest.strip_prefix("also ") {
                        let (n, r) = quoted(r)?;
                        names.push(n.to_string());
                        rest = r;
                    } else if let Some(r) = rest.strip_prefix("unnamed") {
                        names.clear();
                        rest = r.trim();
                    } else {
                        return Err(format!("did not understand \"{rest}\""));
                    }
                }
                self.script.world.atoms.push(AtomInfo { key: id.to_string(), kind, display, names, parent });
                Ok(())
            }
            "relation" => {
                // relation one where(person, time) : where {0} was on {1}
                let (kind, rest) = split_first(rest);
                let single = match kind {
                    "one" => true,
                    "many" => false,
                    _ => return Err("a relation is \"one\" or \"many\"".into()),
                };
                let (head, gloss) = rest.split_once(':').ok_or("a relation needs a description after a colon")?;
                let head = head.trim();
                let (head, clock) = match head.strip_suffix("clock") {
                    Some(h) => (h.trim(), true),
                    None => (head, false),
                };
                let open = head.find('(').ok_or("expected (")?;
                let inside = head[open + 1..].strip_suffix(')').ok_or("expected )")?;
                let arity = if inside.trim().is_empty() { 0 } else { inside.split(',').count() };
                let id = head[..open].trim();
                if self.script.world.rel(id).is_some() {
                    return Err(format!("\"{id}\" is declared twice"));
                }
                self.script.world.rels.push(RelInfo {
                    key: id.to_string(),
                    arity,
                    single,
                    gloss: gloss.trim().to_string(),
                    clock,
                });
                Ok(())
            }
            "rule" => {
                let r = self.rule(rest)?;
                self.script.world.rules.push(r);
                Ok(())
            }
            "truth" => {
                let c = self.script.world.parse_claim(rest)?;
                self.script.world.truth.push(c);
                Ok(())
            }
            "night" => {
                if !rest.is_empty() {
                    self.script.title = quoted(rest)?.0.to_string();
                }
                self.block = Block::Night;
                Ok(())
            }
            "want" => {
                // want inspector learn_ninth 6
                let mut c = Cursor::new(rest);
                let who = c.word()?;
                let who = Who::parse(who).ok_or_else(|| format!("who is \"{who}\"?"))?;
                let id = c.id()?.to_string();
                let strength = c.number()?;
                c.finish()?;
                self.block =
                    Block::Want(Want { id, who, strength, learn: None, until: Vec::new(), more: Vec::new(), at });
                Ok(())
            }
            "paper" | "picture" | "memory" => {
                let (id, rest) = split_first(rest);
                let (title, rest) = if rest.starts_with('"') { quoted(rest)? } else { (id, rest) };
                let from = if rest.is_empty() { String::new() } else { quoted(rest)?.0.to_string() };
                let how = match key {
                    "paper" => How::Paper,
                    "picture" => How::Picture,
                    _ => How::Memory,
                };
                self.block = Block::Item(Item {
                    id: id.to_string(),
                    title: title.to_string(),
                    from,
                    how,
                    known: Vec::new(),
                    sure: if how == How::Memory { 95 } else { 80 },
                    excerpts: Vec::new(),
                    wrong: false,
                    at,
                });
                Ok(())
            }
            "line" => {
                if rest.is_empty() {
                    return Err("a line needs a name".into());
                }
                if self.script.line(rest).is_some() {
                    return Err(format!("there are two lines called \"{rest}\""));
                }
                self.block = Block::Line(Line {
                    id: rest.to_string(),
                    by: Who::Inspector,
                    to: Who::Prisoner,
                    on: None,
                    when: Vec::new(),
                    serves: Vec::new(),
                    answers: Vec::new(),
                    answers_any: false,
                    urgent: false,
                    idle: false,
                    again: false,
                    accuses: false,
                    keeps_floor: false,
                    rank: 0,
                    pieces: Vec::new(),
                    quiet: Vec::new(),
                    replies: Vec::new(),
                    then: Vec::new(),
                    at,
                });
                Ok(())
            }
            "beat" => {
                self.block = Block::Beat(Beat {
                    id: rest.to_string(),
                    who: Who::Inspector,
                    on: None,
                    when: Vec::new(),
                    does: String::new(),
                    texts: Vec::new(),
                    of: None,
                    then: Vec::new(),
                    every: 0,
                    at,
                });
                Ok(())
            }
            "ending" => {
                let (id, rest) = split_first(rest);
                let title = if rest.is_empty() { id.to_string() } else { quoted(rest)?.0.to_string() };
                self.block = Block::Ending(Ending {
                    id: id.to_string(),
                    title,
                    rank: 0,
                    when: Vec::new(),
                    paras: Vec::new(),
                    at,
                });
                Ok(())
            }
            "shared" => {
                self.block = Block::Shared(Ending {
                    id: rest.to_string(),
                    title: String::new(),
                    rank: 0,
                    when: Vec::new(),
                    paras: Vec::new(),
                    at,
                });
                Ok(())
            }
            _ => unreachable!(),
        }
    }

    /// `if A(..) = x and B(..) and ?t + 30 < ?u then C(..) = y`
    fn rule(&self, s: &str) -> Res<Rule> {
        let w = &self.script.world;
        let body = s.strip_prefix("if ").ok_or("a rule starts with \"if\"")?;
        let (ifs, then) = body.split_once(" then ").ok_or("a rule needs a \"then\"")?;
        let mut vars = Vec::new();
        let mut premises = Vec::new();
        let mut guards = Vec::new();
        for part in ifs.split(" and ") {
            let mut c = Cursor::new(part);
            if c.s.starts_with('?') || is_digit_start(c.s) {
                let left = w.term(&mut c, &mut vars)?;
                c.skip();
                let plus = if c.s.starts_with('+') || c.s.starts_with('-') { c.number()? } else { 0 };
                c.skip();
                let op = if c.eat("!=") {
                    Op::Differs
                } else if c.eat("<") {
                    Op::Less
                } else if c.eat(">") {
                    Op::More
                } else if c.eat("=") {
                    Op::Same
                } else {
                    return Err(format!("expected a comparison at \"{}\"", c.s));
                };
                let right = w.term(&mut c, &mut vars)?;
                guards.push(Guard { left, plus, op, right });
                c.finish()?;
            } else {
                let p = w.pattern_at(&mut c, &mut vars, true)?;
                c.finish()?;
                premises.push(p);
            }
        }
        let known = vars.len();
        let mut c = Cursor::new(then);
        let then = w.pattern_at(&mut c, &mut vars, true)?;
        c.finish()?;
        if vars.len() > known {
            return Err("the conclusion uses something the conditions never mention".into());
        }
        if premises.is_empty() {
            return Err("a rule needs at least one fact to start from".into());
        }
        Ok(Rule { text: s.to_string(), premises, guards, then })
    }

    fn night(&mut self, key: &str, rest: &str, _line: &str) -> Res<()> {
        match key {
            "clock" => {
                self.script.start_clock = Cursor::new(rest).quantity()?;
                Ok(())
            }
            "intro" => {
                self.script.intro.push(rest.to_string());
                Ok(())
            }
            _ => Err(format!("a night has no \"{key}\"")),
        }
    }

    fn want(&mut self, w: &mut Want, key: &str, rest: &str) -> Res<()> {
        match key {
            "learn" => w.learn = Some(self.script.world.parse_pattern(rest)?),
            "until" => {
                let c = self.cond(rest)?;
                w.until.push(c)
            }
            "more" | "less" => {
                let mut c = Cursor::new(rest);
                let n = c.number()?;
                let n = if key == "less" { -n } else { n };
                let r = c.s.trim().strip_prefix("when ").ok_or("expected \"when\"")?.to_string();
                w.more.push((n, self.cond(&r)?));
            }
            _ => return Err(format!("a want has no \"{key}\"")),
        }
        Ok(())
    }

    fn cond(&self, s: &str) -> Res<Cond> {
        if s.contains(" or ") {
            let parts: Res<Vec<Cond>> = s.split(" or ").map(|p| self.cond(p)).collect();
            return Ok(Cond::Any(parts?));
        }
        let w = &self.script.world;
        let mut c = Cursor::new(s);
        if c.word_is("not") {
            // "not where(..)" never appears bare: a condition always starts with a verb.
            return Ok(Cond::Not(Box::new(self.cond(c.s)?)));
        }
        for who in [Who::Inspector, Who::Prisoner] {
            let tag = format!("{}:", who.name());
            if c.eat(&tag) {
                return Ok(Cond::In(who, Box::new(self.cond(c.s)?)));
            }
        }
        let verb = c.word()?;
        let mut vars = Vec::new();
        let out = match verb {
            "knows" => Cond::Knows(w.pattern_at(&mut c, &mut vars, false)?),
            "believes" => {
                let p = w.pattern_at(&mut c, &mut vars, true)?;
                let sure = if c.word_is("sure") { c.number()? } else { 40 };
                Cond::Believes(p, sure)
            }
            "told" => Cond::Told(w.pattern_at(&mut c, &mut vars, false)?),
            "said" => Cond::Said(w.pattern_at(&mut c, &mut vars, false)?),
            "latest" => Cond::Latest(w.pattern_at(&mut c, &mut vars, false)?),
            "clash" => Cond::Clash(self.clash_filter(&mut c)?),
            "asked" => {
                let p = w.pattern_at(&mut c, &mut vars, false)?;
                if c.end() { Cond::Asked(p, Cmp::AtLeast, 1) } else { Cond::Asked(p, c.cmp()?, c.number()?) }
            }
            "unanswered" => {
                Cond::Unanswered(if c.end() { None } else { Some(w.pattern_at(&mut c, &mut vars, false)?) })
            }
            "heard" => {
                let n = c.word()?;
                Cond::HeardName(w.atom(n).ok_or_else(|| format!("nothing is called \"{n}\""))?)
            }
            "after" => Cond::LineSaid(c.id()?.to_string(), usize::MAX),
            "feels" => {
                let f = c.word()?;
                let f = lookup(FEELS, f).ok_or_else(|| format!("no feeling is called \"{f}\""))?;
                Cond::Feels(f, c.cmp()?, c.number()?)
            }
            "suspects" => {
                let n = c.word()?;
                let who = Who::parse(n).ok_or_else(|| format!("who is \"{n}\"?"))?;
                Cond::Suspects(who, c.cmp()?, c.number()?)
            }
            "turn" => Cond::Turn(c.cmp()?, c.number()?),
            "accused" => Cond::Accused(c.cmp()?, c.number()?),
            "mute" => Cond::Mute(c.cmp()?, c.number()?),
            "passed" => Cond::Passed(c.cmp()?, c.number()?),
            "clock" => Cond::Clock(c.cmp()?, c.quantity()?),
            "tape" => Cond::Tape(match c.word()? {
                "on" => true,
                "off" => false,
                o => return Err(format!("the tape is on or off, not \"{o}\"")),
            }),
            "remembers" => Cond::Remembers(c.id()?.to_string()),
            "seen" => Cond::Seen(c.id()?.to_string(), usize::MAX),
            "wanting" => Cond::WantOpen(c.id()?.to_string(), usize::MAX),
            "just" => match c.word()? {
                "claim" => Cond::JustClaim(w.pattern_at(&mut c, &mut vars, false)?),
                "act" => {
                    let a = c.word()?;
                    Cond::JustAct(lookup(ACTS, a).ok_or_else(|| format!("no act is called \"{a}\""))?)
                }
                "name" => Cond::JustName(if c.end() {
                    None
                } else {
                    let n = c.word()?;
                    Some(w.atom(n).ok_or_else(|| format!("nothing is called \"{n}\""))?)
                }),
                "asked" => Cond::JustAsked(if c.end() { None } else { Some(w.pattern_at(&mut c, &mut vars, false)?) }),
                "tone" => {
                    let t = c.word()?;
                    Cond::JustTone(lookup(TONES, t).ok_or_else(|| format!("no tone is called \"{t}\""))?)
                }
                "voice" => Cond::JustVoice,
                "excuse" => Cond::JustExcuse,
                "accused" => Cond::JustAccused,
                o => return Err(format!("\"just {o}\" means nothing")),
            },
            o => return Err(format!("no condition starts with \"{o}\"")),
        };
        c.finish()?;
        Ok(out)
    }

    /// `facts,name on where(_, ninth) except left(_) of matis about interpreter fresh paper`
    fn clash_filter(&self, c: &mut Cursor) -> Res<ClashFilter> {
        let w = &self.script.world;
        let mut f = ClashFilter::default();
        while !c.end() {
            if c.word_is("on") {
                f.slots.push(w.pattern_at(c, &mut Vec::new(), false)?);
            } else if c.word_is("except") {
                f.except.push(w.pattern_at(c, &mut Vec::new(), false)?);
            } else if c.word_is("of") {
                let n = c.word()?;
                f.name = Some(w.atom(n).ok_or_else(|| format!("nothing is called \"{n}\""))?);
            } else if c.word_is("about") {
                let n = c.word()?;
                f.about = Some(Who::parse(n).ok_or_else(|| format!("who is \"{n}\"?"))?);
            } else if c.word_is("fresh") {
                f.fresh = true;
            } else if c.word_is("paper") {
                f.paper = Some(true);
            } else if c.word_is("spoken") {
                f.paper = Some(false);
            } else if c.word_is("any") || c.eat(",") {
            } else {
                let k = c.word()?;
                f.kinds.push(lookup(CLASHES, k).ok_or_else(|| format!("no clash is called \"{k}\""))?);
            }
        }
        Ok(f)
    }

    fn what(&self, c: &mut Cursor) -> Res<What> {
        if c.eat("$") {
            let q = c.word()?;
            return Ok(What::Quoted(lookup(QUOTES, q).ok_or_else(|| format!("nothing is quoted as ${q}"))?));
        }
        Ok(What::Is(self.script.world.claim_at(c)?))
    }

    /// Things that can be said about one way of saying a piece.
    fn text_attr(&self, t: &mut Text, key: &str, rest: &str) -> Res<bool> {
        let mut c = Cursor::new(rest);
        match key {
            "claim" | "maybe" => t.means.push(Meaning::Claim { what: self.what(&mut c)?, maybe: key == "maybe" }),
            "ask" => {
                c.skip();
                if c.eat("$") {
                    let q = c.word()?;
                    t.means.push(Meaning::AskAgain(
                        lookup(QUOTES, q).ok_or_else(|| format!("nothing is quoted as ${q}"))?,
                    ));
                } else {
                    t.means.push(Meaning::Ask(self.script.world.slot_at(&mut c)?));
                }
            }
            "said" => t.means.push(Meaning::Said(self.what(&mut c)?)),
            "deny" => t.means.push(Meaning::Deny(self.what(&mut c)?)),
            "act" => {
                let a = c.word()?;
                t.means.push(Meaning::Act(lookup(ACTS, a).ok_or_else(|| format!("no act is called \"{a}\""))?));
            }
            "excuse" => t.means.push(Meaning::Excuse(c.word()?.to_string())),
            "tone" => {
                let a = c.word()?;
                t.tone = lookup(TONES, a).ok_or_else(|| format!("no tone is called \"{a}\""))?;
            }
            "show" => {
                let a = c.word()?;
                t.shows.push(lookup(SHOWS, a).ok_or_else(|| format!("nobody can show \"{a}\""))?);
            }
            "feel" => {
                let a = c.word()?;
                let f = lookup(FEELS, a).ok_or_else(|| format!("no feeling is called \"{a}\""))?;
                t.feels.push((f, c.number()?));
            }
            "yes" => t.yes = Some(true),
            "no" => t.yes = Some(false),
            "lie" => t.lie = true,
            "mistaken" => t.mistaken = true,
            "honest" => t.honest = true,
            "remember" => t.flags.push(c.id()?.to_string()),
            "settles" => t.settles.push(self.script.world.slot_at(&mut c)?),
            _ => return Ok(false),
        }
        c.finish()?;
        Ok(true)
    }

    fn effect(&self, key: &str, rest: &str) -> Res<Option<Effect>> {
        let mut c = Cursor::new(rest);
        let e = match key {
            "tape" => Effect::Tape(match c.word()? {
                "on" => true,
                "off" => false,
                o => return Err(format!("the tape is on or off, not \"{o}\"")),
            }),
            "shows" => Effect::ShowItem(c.id()?.to_string(), usize::MAX),
            "marks" => Effect::Remember(c.id()?.to_string()),
            "moves" => {
                let a = c.word()?;
                let f = lookup(FEELS, a).ok_or_else(|| format!("no feeling is called \"{a}\""))?;
                Effect::Feel(f, c.number()?)
            }
            "turns" => Effect::Turn {
                away: match c.word()? {
                    "away" => true,
                    "back" => false,
                    o => return Err(format!("somebody turns away or back, not \"{o}\"")),
                },
            },
            "ends" => Effect::End,
            _ => return Ok(None),
        };
        c.finish()?;
        Ok(Some(e))
    }

    fn item(&mut self, i: &mut Item, key: &str, rest: &str, line: &str) -> Res<()> {
        if let Some(words) = line.strip_prefix("- ") {
            i.excerpts.push(Text::plain(words.trim(), self.at));
            self.last = Slotted::Excerpt;
            return Ok(());
        }
        match key {
            "known" => {
                for w in rest.split_whitespace() {
                    i.known.push(Who::parse(w).ok_or_else(|| format!("who is \"{w}\"?"))?);
                }
            }
            "sure" => i.sure = Cursor::new(rest).number()?,
            "wrong" => i.wrong = true,
            _ => {
                if self.last == Slotted::Excerpt {
                    let t = i.excerpts.last_mut().unwrap();
                    if self.text_attr(t, key, rest)? {
                        return Ok(());
                    }
                }
                return Err(format!("a paper has no \"{key}\""));
            }
        }
        Ok(())
    }

    fn line(&mut self, l: &mut Line, key: &str, rest: &str, line: &str) -> Res<()> {
        let at = self.at;
        if let Some(words) = line.strip_prefix("- ") {
            l.pieces.push(Piece {
                text: Some(Text::plain(words.trim(), at)),
                soft: None,
                sharp: None,
                alts: vec![],
                at,
            });
            self.last = Slotted::Text;
            return Ok(());
        }
        if line == "+" {
            l.pieces.push(Piece { text: None, soft: None, sharp: None, alts: vec![], at });
            self.last = Slotted::None;
            return Ok(());
        }
        if let Some((k, words)) = line.split_once(':') {
            let words = words.trim();
            let slot = match k {
                "soft" => Slotted::Soft,
                "sharp" => Slotted::Sharp,
                "alt" => Slotted::Alt,
                "quiet" => Slotted::Quiet,
                "reply" => Slotted::Reply,
                _ => Slotted::None,
            };
            if slot != Slotted::None {
                if words.is_empty() {
                    return Err(format!("{k} has no words"));
                }
                let mut t = Text::plain(words, at);
                match slot {
                    Slotted::Quiet => l.quiet.push(t),
                    Slotted::Reply => l.replies.push(t),
                    _ => {
                        let p = l.pieces.last_mut().ok_or("this belongs to a piece, and there is none yet")?;
                        if slot != Slotted::Alt {
                            // Softer and sharper keep the meaning unless told otherwise.
                            let base = p.text.as_ref().ok_or("an opening has nothing to soften")?;
                            t.means = base.means.clone();
                            t.yes = base.yes;
                            t.tone = base.tone;
                        }
                        match slot {
                            Slotted::Soft if p.soft.is_none() => p.soft = Some(t),
                            Slotted::Sharp if p.sharp.is_none() => p.sharp = Some(t),
                            Slotted::Alt => p.alts.push(t),
                            _ => return Err(format!("this piece already has a {k}")),
                        }
                    }
                }
                self.last = slot;
                return Ok(());
            }
        }
        // Attributes of the last text.
        let t = match self.last {
            Slotted::Text => l.pieces.last_mut().and_then(|p| p.text.as_mut()),
            Slotted::Soft => l.pieces.last_mut().and_then(|p| p.soft.as_mut()),
            Slotted::Sharp => l.pieces.last_mut().and_then(|p| p.sharp.as_mut()),
            Slotted::Alt => l.pieces.last_mut().and_then(|p| p.alts.last_mut()),
            Slotted::Quiet => l.quiet.last_mut(),
            Slotted::Reply => l.replies.last_mut(),
            _ => None,
        };
        if let Some(t) = t {
            if key == "means" {
                // "means nothing" and "means instead" drop what was inherited.
                if rest == "nothing" || rest == "instead" {
                    t.means.clear();
                    t.yes = None;
                    return Ok(());
                }
                return Err("expected \"means nothing\" or \"means instead\"".into());
            }
            if self.text_attr(t, key, rest)? {
                return Ok(());
            }
        }
        match key {
            "by" => {
                let mut c = Cursor::new(rest);
                let n = c.word()?;
                l.by = Who::parse(n).ok_or_else(|| format!("who is \"{n}\"?"))?;
                l.to = l.by.other();
                if c.word_is("to") {
                    let n = c.word()?;
                    l.to = Who::parse(n).ok_or_else(|| format!("who is \"{n}\"?"))?;
                }
                c.finish()?;
                if l.by == Who::Interpreter || l.by == l.to {
                    return Err("lines are said by the inspector or the prisoner, to somebody else".into());
                }
            }
            "when" => l.when.push(self.cond(rest)?),
            "on" => {
                let mut c = Cursor::new(rest);
                l.on = Some(if c.word_is("clash") {
                    Trigger::Clash(self.clash_filter(&mut c)?)
                } else if c.word_is("unanswered") {
                    Trigger::Unanswered(if c.end() {
                        None
                    } else {
                        Some(self.script.world.pattern_at(&mut c, &mut Vec::new(), false)?)
                    })
                } else {
                    return Err("\"on\" is followed by clash or unanswered".into());
                });
                c.finish()?;
            }
            "serves" => l.serves.extend(rest.split_whitespace().map(|w| (w.to_string(), usize::MAX))),
            "answers" => {
                if rest == "anything" {
                    l.answers_any = true;
                } else {
                    l.answers.push(self.script.world.parse_pattern(rest)?);
                }
            }
            "urgent" => l.urgent = true,
            "idle" => l.idle = true,
            "again" => l.again = true,
            "accuses" => l.accuses = true,
            "holds" => l.keeps_floor = true,
            "rank" => l.rank = Cursor::new(rest).number()?,
            _ => match self.effect(key, rest)? {
                Some(e) => l.then.push(e),
                None => return Err(format!("a line has no \"{key}\"")),
            },
        }
        Ok(())
    }

    fn beat(&mut self, b: &mut Beat, key: &str, rest: &str) -> Res<()> {
        match key {
            "by" | "when" | "on" | "every" | "tape" | "shows" | "marks" | "moves" | "turns" if b.of.is_some() => {
                return Err(format!("\"{key}\" belongs before the first text of a beat with several gestures"));
            }
            "by" => b.who = Who::parse(rest).ok_or_else(|| format!("who is \"{rest}\"?"))?,
            "when" => {
                let c = self.cond(rest)?;
                b.when.push(c)
            }
            "on" => {
                let mut c = Cursor::new(rest);
                if !c.word_is("clash") {
                    return Err("a beat is \"on clash ...\"".into());
                }
                b.on = Some(self.clash_filter(&mut c)?);
            }
            // A gesture after a text: one more way to play the same beat.
            "does" if !b.texts.is_empty() => {
                let of = b.of.unwrap_or(self.script.beats.len());
                let more = Beat {
                    on: None,
                    when: Vec::new(),
                    then: Vec::new(),
                    texts: Vec::new(),
                    does: rest.to_string(),
                    of: Some(of),
                    every: 0,
                    ..b.clone()
                };
                self.script.beats.push(std::mem::replace(b, more));
            }
            "does" => b.does = rest.to_string(),
            "text" => b.texts.push(rest.to_string()),
            "every" => b.every = Cursor::new(rest).number()?.max(0) as u32,
            _ => match self.effect(key, rest)? {
                Some(e) => b.then.push(e),
                None => return Err(format!("a beat has no \"{key}\"")),
            },
        }
        Ok(())
    }

    fn ending(&mut self, e: &mut Ending, key: &str, rest: &str) -> Res<()> {
        match key {
            "rank" => e.rank = Cursor::new(rest).number()?,
            "when" => {
                let c = self.cond(rest)?;
                e.when.push(c)
            }
            "para" => e.paras.push(Para { words: rest.to_string(), only: Vec::new(), group: None }),
            "use" => {
                let (_, paras) = self
                    .shared
                    .iter()
                    .find(|(id, _)| id == rest)
                    .ok_or_else(|| format!("nothing shared is called \"{rest}\""))?;
                e.paras.extend(paras.iter().cloned());
            }
            "only" => {
                let c = self.cond(rest)?;
                let last = e.paras.last_mut().filter(|p| p.group.is_none());
                last.ok_or("\"only\" follows a paragraph")?.only.push(c);
            }
            _ => return Err(format!("an ending has no \"{key}\"")),
        }
        Ok(())
    }

    /// Turn names of lines, papers and wants into positions.
    fn link(&mut self) {
        let lines: Vec<String> = self.script.lines.iter().map(|l| l.id.clone()).collect();
        let items: Vec<String> = self.script.items.iter().map(|i| i.id.clone()).collect();
        let wants: Vec<String> = self.script.wants.iter().map(|w| w.id.clone()).collect();
        let mut missing: Vec<(usize, String)> = Vec::new();
        let mut bad = |at: usize, what: String| missing.push((at, what));

        fn cond(c: &mut Cond, l: &[String], i: &[String], w: &[String], at: usize, bad: &mut dyn FnMut(usize, String)) {
            let find = |v: &[String], k: &str| v.iter().position(|x| x == k);
            match c {
                Cond::Not(c) | Cond::In(_, c) => cond(c, l, i, w, at, bad),
                Cond::Any(cs) => cs.iter_mut().for_each(|c| cond(c, l, i, w, at, bad)),
                Cond::LineSaid(id, n) => match find(l, id) {
                    Some(k) => *n = k,
                    None => bad(at, format!("no line is called \"{id}\"")),
                },
                Cond::Seen(id, n) => match find(i, id) {
                    Some(k) => *n = k,
                    None => bad(at, format!("no paper is called \"{id}\"")),
                },
                Cond::WantOpen(id, n) => match find(w, id) {
                    Some(k) => *n = k,
                    None => bad(at, format!("no want is called \"{id}\"")),
                },
                _ => {}
            }
        }
        fn effects(es: &mut [Effect], i: &[String], at: usize, bad: &mut dyn FnMut(usize, String)) {
            for e in es {
                if let Effect::ShowItem(id, n) = e {
                    match i.iter().position(|x| x == id) {
                        Some(k) => *n = k,
                        None => bad(at, format!("no paper is called \"{id}\"")),
                    }
                }
            }
        }
        for l in &mut self.script.lines {
            for c in &mut l.when {
                cond(c, &lines, &items, &wants, l.at, &mut bad);
            }
            for (id, n) in &mut l.serves {
                match wants.iter().position(|x| x == id) {
                    Some(k) => *n = k,
                    None => bad(l.at, format!("no want is called \"{id}\"")),
                }
            }
            l.serves.retain(|(_, n)| *n != usize::MAX);
            effects(&mut l.then, &items, l.at, &mut bad);
        }
        for b in &mut self.script.beats {
            for c in &mut b.when {
                cond(c, &lines, &items, &wants, b.at, &mut bad);
            }
            effects(&mut b.then, &items, b.at, &mut bad);
        }
        for w in &mut self.script.wants {
            for c in w.until.iter_mut().chain(w.more.iter_mut().map(|(_, c)| c)) {
                cond(c, &lines, &items, &wants, w.at, &mut bad);
            }
        }
        for e in &mut self.script.endings {
            for c in e.when.iter_mut().chain(e.paras.iter_mut().flat_map(|p| p.only.iter_mut())) {
                cond(c, &lines, &items, &wants, e.at, &mut bad);
            }
        }
        for (at, what) in missing {
            let place = self.script.place(at);
            self.problems.push(Problem { place, what });
        }
    }
}
