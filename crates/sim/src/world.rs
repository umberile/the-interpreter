//! What can be talked about: things, questions that have answers, claims, and the
//! plain logic that says when two claims cannot both be so.

use std::fmt;

/// The three people in the room.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Who {
    Inspector,
    Prisoner,
    Interpreter,
}

impl Who {
    pub fn parse(s: &str) -> Option<Who> {
        Some(match s {
            "inspector" => Who::Inspector,
            "prisoner" => Who::Prisoner,
            "interpreter" | "you" => Who::Interpreter,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Who::Inspector => "inspector",
            Who::Prisoner => "prisoner",
            Who::Interpreter => "interpreter",
        }
    }
    /// The person across the table, for the two who need an interpreter.
    pub fn other(self) -> Who {
        match self {
            Who::Inspector => Who::Prisoner,
            Who::Prisoner => Who::Inspector,
            Who::Interpreter => Who::Interpreter,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Atom(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Rel(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Person,
    Place,
    Thing,
    Time,
    /// A plain value: yes, no, sister, drowned.
    Plain,
}

#[derive(Clone, Debug)]
pub struct AtomInfo {
    pub key: String,
    pub kind: Kind,
    pub display: String,
    /// Words that count as this name when anybody says them. Empty for things
    /// that have no name of their own, such as "the landing".
    pub names: Vec<String>,
    /// The vaguer value this one lies inside.
    pub parent: Option<Atom>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Value {
    Atom(Atom),
    /// A number, or a time of night in minutes (after midnight counts past 1440).
    Num(i32),
    Range(i32, i32),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Slot {
    pub rel: Rel,
    pub args: Vec<Atom>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Claim {
    pub slot: Slot,
    pub value: Value,
    pub not: bool,
}

#[derive(Clone, Debug)]
pub struct RelInfo {
    pub key: String,
    pub arity: usize,
    /// True when a slot has one true value, so two different values clash.
    pub single: bool,
    /// "where {0} was on {1}": completes "She wants to know ...".
    pub gloss: String,
    /// Values are clock times rather than counts (only affects display).
    pub clock: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Term {
    Var(u8),
    Is(Value),
    Any,
}

/// A claim with holes. Used in rules, conditions and reply matching.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pattern {
    pub rel: Rel,
    pub args: Vec<Term>,
    /// `Any` when only the slot matters.
    pub value: Term,
    pub not: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Less,
    More,
    Same,
    Differs,
}

/// `?a + 30 < ?b`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Guard {
    pub left: Term,
    pub plus: i32,
    pub op: Op,
    pub right: Term,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub text: String,
    pub premises: Vec<Pattern>,
    pub guards: Vec<Guard>,
    pub then: Pattern,
}

pub const VARS: usize = 8;
pub type Bindings = [Option<Value>; VARS];

#[derive(Clone, Debug, Default)]
pub struct World {
    pub atoms: Vec<AtomInfo>,
    pub rels: Vec<RelInfo>,
    pub rules: Vec<Rule>,
    /// What really happened. Only the checker may look at this.
    pub truth: Vec<Claim>,
}

impl World {
    pub fn atom(&self, key: &str) -> Option<Atom> {
        self.atoms.iter().position(|a| a.key == key).map(|i| Atom(i as u16))
    }
    pub fn rel(&self, key: &str) -> Option<Rel> {
        self.rels.iter().position(|r| r.key == key).map(|i| Rel(i as u16))
    }
    pub fn info(&self, a: Atom) -> &AtomInfo {
        &self.atoms[a.0 as usize]
    }
    pub fn rel_info(&self, r: Rel) -> &RelInfo {
        &self.rels[r.0 as usize]
    }

    /// Does the sharper value lie inside the vaguer one?
    pub fn within(&self, sharp: Value, vague: Value) -> bool {
        match (sharp, vague) {
            (Value::Atom(a), Value::Atom(b)) => {
                let mut at = Some(a);
                while let Some(x) = at {
                    if x == b {
                        return true;
                    }
                    at = self.info(x).parent;
                }
                false
            }
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Num(a), Value::Range(lo, hi)) => lo <= a && a <= hi,
            (Value::Range(a, b), Value::Range(lo, hi)) => lo <= a && b <= hi,
            (Value::Range(a, b), Value::Num(n)) => a == n && b == n,
            _ => false,
        }
    }

    /// Could both values be true of the same slot?
    pub fn compatible(&self, a: Value, b: Value) -> bool {
        if self.within(a, b) || self.within(b, a) {
            return true;
        }
        matches!((a, b), (Value::Range(a0, a1), Value::Range(b0, b1)) if a0 <= b1 && b0 <= a1)
    }

    /// Two claims that cannot both be so.
    pub fn clash(&self, a: &Claim, b: &Claim) -> bool {
        if a.slot != b.slot {
            return false;
        }
        match (a.not, b.not) {
            (true, true) => false,
            (false, true) => self.within(a.value, b.value),
            (true, false) => self.within(b.value, a.value),
            (false, false) => self.rel_info(a.slot.rel).single && !self.compatible(a.value, b.value),
        }
    }

    /// If `a` is so, is `b` certainly so?
    pub fn entails(&self, a: &Claim, b: &Claim) -> bool {
        if a.slot != b.slot {
            return false;
        }
        match (a.not, b.not) {
            (false, false) => self.within(a.value, b.value),
            (true, true) => self.within(b.value, a.value),
            (false, true) => self.rel_info(a.slot.rel).single && !self.compatible(a.value, b.value),
            (true, false) => false,
        }
    }

    /// A claim, and whatever must be so because of it alone: only rules with a single condition.
    pub fn follows(&self, claim: &Claim) -> Vec<Claim> {
        let mut out = vec![claim.clone()];
        let mut at = 0;
        while at < out.len() {
            for r in self.rules.iter().filter(|r| r.premises.len() == 1) {
                let mut bind = [None; VARS];
                if self.match_claim(&r.premises[0], &out[at], &mut bind)
                    && r.guards.iter().all(|g| self.guard_ok(g, &bind))
                {
                    if let Some(c) = self.fill(&r.then, &bind).filter(|c| !out.contains(c)) {
                        out.push(c);
                    }
                }
            }
            at += 1;
        }
        out
    }

    /// Two claims about the same slot that say the same thing, one perhaps more vaguely.
    pub fn agrees(&self, a: &Claim, b: &Claim) -> bool {
        a.slot == b.slot
            && a.not == b.not
            && if self.rel_info(a.slot.rel).single {
                self.compatible(a.value, b.value)
            } else {
                self.within(a.value, b.value) || self.within(b.value, a.value)
            }
    }

    fn match_term(&self, term: Term, value: Value, bind: &mut Bindings) -> bool {
        match term {
            Term::Any => true,
            Term::Is(v) => self.within(value, v),
            Term::Var(i) => match bind[i as usize] {
                Some(v) => self.within(value, v) || self.within(v, value),
                None => {
                    bind[i as usize] = Some(value);
                    true
                }
            },
        }
    }

    pub fn match_slot(&self, pat: &Pattern, slot: &Slot, bind: &mut Bindings) -> bool {
        pat.rel == slot.rel
            && pat.args.len() == slot.args.len()
            && pat.args.iter().zip(&slot.args).all(|(t, a)| self.match_term(*t, Value::Atom(*a), bind))
    }

    /// Does this claim satisfy the pattern (value included)?
    pub fn match_claim(&self, pat: &Pattern, claim: &Claim, bind: &mut Bindings) -> bool {
        if !self.match_slot(pat, &claim.slot, bind) {
            return false;
        }
        if pat.value == Term::Any {
            return true;
        }
        pat.not == claim.not && self.match_term(pat.value, claim.value, bind)
    }

    pub fn guard_ok(&self, g: &Guard, bind: &Bindings) -> bool {
        let get = |t: Term| match t {
            Term::Is(v) => Some(v),
            Term::Var(i) => bind[i as usize],
            Term::Any => None,
        };
        let (Some(l), Some(r)) = (get(g.left), get(g.right)) else { return false };
        match g.op {
            Op::Same => self.compatible(l, r),
            Op::Differs => !self.compatible(l, r),
            Op::Less | Op::More => {
                let span = |v: Value| match v {
                    Value::Num(n) => Some((n, n)),
                    Value::Range(a, b) => Some((a, b)),
                    Value::Atom(_) => None,
                };
                let (Some((l0, l1)), Some((r0, r1))) = (span(l), span(r)) else { return false };
                // Only certain when the whole range is on one side.
                if g.op == Op::Less { l1 + g.plus < r0 } else { l0 + g.plus > r1 }
            }
        }
    }

    pub fn fill(&self, pat: &Pattern, bind: &Bindings) -> Option<Claim> {
        let term = |t: Term| match t {
            Term::Is(v) => Some(v),
            Term::Var(i) => bind[i as usize],
            Term::Any => None,
        };
        let mut args = Vec::with_capacity(pat.args.len());
        for t in &pat.args {
            match term(*t)? {
                Value::Atom(a) => args.push(a),
                _ => return None,
            }
        }
        Some(Claim { slot: Slot { rel: pat.rel, args }, value: term(pat.value)?, not: pat.not })
    }

    pub fn show_value(&self, v: Value, clock: bool) -> String {
        let num = |n: i32| if clock { format!("{:02}.{:02}", (n / 60) % 24, n % 60) } else { n.to_string() };
        match v {
            Value::Atom(a) => self.info(a).display.clone(),
            Value::Num(n) => num(n),
            Value::Range(a, b) => format!("{} to {}", num(a), num(b)),
        }
    }

    /// "where Ilo was on the night of the ninth"
    pub fn gloss(&self, slot: &Slot) -> String {
        let mut out = self.rel_info(slot.rel).gloss.clone();
        for (i, a) in slot.args.iter().enumerate() {
            out = out.replace(&format!("{{{i}}}"), &self.info(*a).display);
        }
        out
    }

    /// The names of people and places that can be heard in some words.
    pub fn names_in(&self, words: &str) -> Vec<Atom> {
        let tokens: Vec<&str> = words
            .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '\u{2019}' || c == '-'))
            .filter(|t| !t.is_empty())
            .collect();
        let bare = |t: &str| -> String {
            let t = t.trim_matches(|c| c == '\'' || c == '\u{2019}' || c == '-');
            t.strip_suffix("'s").or_else(|| t.strip_suffix("\u{2019}s")).unwrap_or(t).to_string()
        };
        let tokens: Vec<String> = tokens.into_iter().map(bare).collect();
        let mut found = Vec::new();
        for (i, info) in self.atoms.iter().enumerate() {
            let hit = info.names.iter().any(|n| {
                let parts: Vec<&str> = n.split(' ').collect();
                tokens.windows(parts.len()).any(|w| w.iter().zip(&parts).all(|(a, b)| a == b))
            });
            if hit {
                found.push(Atom(i as u16));
            }
        }
        found
    }

    pub fn show_claim(&self, c: &Claim) -> ClaimText<'_> {
        ClaimText { world: self, claim: c.clone() }
    }
    pub fn show_slot(&self, s: &Slot) -> String {
        let args: Vec<&str> = s.args.iter().map(|a| self.info(*a).key.as_str()).collect();
        format!("{}({})", self.rel_info(s.rel).key, args.join(", "))
    }
}

/// A claim written the way the content files write it.
pub struct ClaimText<'a> {
    world: &'a World,
    claim: Claim,
}

impl fmt::Display for ClaimText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.claim.not {
            f.write_str("not ")?;
        }
        write!(f, "{} = ", self.world.show_slot(&self.claim.slot))?;
        match self.claim.value {
            Value::Atom(a) => f.write_str(&self.world.info(a).key),
            v => f.write_str(&self.world.show_value(v, self.world.rel_info(self.claim.slot.rel).clock)),
        }
    }
}

/// How long some words take to say, in syllables. Counted on the English, and the
/// invented speech is generated to the same count, so what you read is what is heard.
pub fn syllables(words: &str) -> u32 {
    let mut total = 0;
    for w in words.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}') {
        if w.is_empty() {
            continue;
        }
        if w.chars().all(|c| c.is_ascii_digit()) {
            total += w.len() as u32 + 1;
            continue;
        }
        let lower = w.to_lowercase();
        let mut n = 0;
        let mut was_vowel = false;
        for c in lower.chars() {
            let v = matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
            if v && !was_vowel {
                n += 1;
            }
            was_vowel = v;
        }
        if n > 1 && lower.ends_with('e') && !lower.ends_with("le") {
            n -= 1;
        }
        if n > 1 && lower.ends_with("ed") && !lower.ends_with("ted") && !lower.ends_with("ded") {
            n -= 1;
        }
        total += n.max(1);
    }
    total
}
