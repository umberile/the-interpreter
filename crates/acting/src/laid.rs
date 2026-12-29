//! What the night has put on the table, and what a hand moves about there. Read from what was shown, said and
//! done, so that a night opened in the middle has the same things lying about as one that was watched.

use crate::exactly::exactly;
use glam::{Mat4, Vec3, vec3};
use interp_sim::*;
use interp_stage::{Place, Thing};

/// Something on its way over the table, under somebody's fingers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Push {
    pub what: Thing,
    /// Where it lies already. What does not comes out of a pocket or from under the folder.
    pub from: Option<Mat4>,
    pub to: Mat4,
    /// Lies under it and goes with it.
    pub under: Option<Thing>,
    /// It stays there. If not, it is taken back once it has been seen.
    pub stays: bool,
}
impl Default for Push {
    /// Some paper that is only shown.
    fn default() -> Push {
        Push { what: Thing::Sheet, from: None, to: place(Thing::Sheet), under: None, stays: false }
    }
}
impl Push {
    /// How high its top is over the table: where fingertips are that push it.
    pub fn tall(&self) -> f32 {
        solid(self.what).map(|s| s.1).unwrap_or(0.0)
    }
    /// The way from the thing to what goes along under it.
    pub fn along(&self) -> Option<(Thing, Mat4)> {
        self.under.map(|u| (u, place(self.what).inverse() * place(u)))
    }
}

/// Radius and height of what stands on the table.
pub fn solid(t: Thing) -> Option<(f32, f32)> {
    match t {
        Thing::Tin => Some((4.7, 3.5)),
        Thing::Shoes => Some((6.0, 5.6)),
        Thing::Bread => Some((6.0, 6.0)),
        _ => None,
    }
}

/// Where his bowl stands: behind his far hand, out of the way of everything that is put on the table later.
pub const BOWL: Vec3 = vec3(-7.0, 0.0, -13.0);

/// Where each thing lies that is brought in the course of a night: between their arms however they sit, and all of
/// them at once if it comes to that.
pub fn place(t: Thing) -> Mat4 {
    let (x, z, turn, up) = match t {
        Thing::Typed => (1.5, 8.0, -7.0, 0.0),
        Thing::Letter => (-1.0, 12.0, 9.0, 0.3),
        Thing::Receipt => (4.0, 16.5, -12.0, 0.35),
        Thing::Sheet => (-2.0, 18.0, 8.0, 0.4),
        Thing::Tin => (4.5, 0.5, -12.0, 0.4),
        Thing::Shoes => (-1.5, 7.0, 24.0, 0.45),
        Thing::Bread => (-3.0, 0.0, 24.0, 0.0),
        Thing::Soup => (BOWL.x, BOWL.z, 0.0, 0.0),
        _ => return t.place().at,
    };
    Mat4::from_translation(vec3(0.0, up, 0.0)) * Place::flat(x, z, turn).at
}
/// Pushed over to the one who gets it back.
fn given(t: Thing, to: Who) -> Mat4 {
    let side = if to == Who::Prisoner { vec3(-5.5, 0.4, 10.0) } else { vec3(6.0, 0.4, 4.0) };
    Mat4::from_translation(side) * Mat4::from_quat(place(t).to_scale_rotation_translation().1)
}

/// What the stage has for an item of the content files, by what it is called there.
pub fn thing(item: &Item) -> Thing {
    let list: [(&[&str], Thing); 9] = [
        (&["note", "page", "statement"], Thing::Letter),
        (&["receipt", "bill"], Thing::Receipt),
        (&["slip", "form", "card"], Thing::Sheet),
        (&["unsigned", "typed", "report", "order", "certificate"], Thing::Typed),
        (&["letter"], Thing::Letter),
        (&["tin", "lid"], Thing::Tin),
        (&["shoes"], Thing::Shoes),
        (&["soup", "bowl"], Thing::Soup),
        (&["bread", "loaf"], Thing::Bread),
    ];
    let has = |w: &str| words(&item.title).any(|t| t == w);
    list.iter().find(|(words, _)| words.iter().any(|w| has(w))).map(|l| l.1).unwrap_or(Thing::Sheet)
}
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}
fn word<'a>(does: &'a str, who: Who, text: &str) -> &'a str {
    exactly(who, does, text).unwrap_or(does)
}
/// The things a sentence names, in its order.
fn named(text: &str, who: Who) -> Vec<Thing> {
    words(text)
        .filter_map(|w| {
            Some(match w.as_str() {
                "tin" => Thing::Tin,
                "cup" if who == Who::Inspector => Thing::ChippedCup,
                "cup" | "glass" | "water" => Thing::Water,
                "bread" | "loaf" => Thing::Bread,
                "shoes" => Thing::Shoes,
                "receipt" => Thing::Receipt,
                "slip" => Thing::Sheet,
                _ => return None,
            })
        })
        .collect()
}
/// A number of fingers in a sentence.
pub fn number(text: &str) -> Option<usize> {
    let list = ["one", "two", "three", "four", "five"];
    let all = text.contains("all the fingers") || text.contains("spreads the fingers");
    words(text).find_map(|w| list.iter().position(|l| *l == w)).map(|n| n + 1).or(all.then_some(5))
}

/// Everything that was brought and where it lies now, in the order it came.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid(pub Vec<(Thing, Mat4)>);

impl Laid {
    pub fn at(&self, t: Thing) -> Option<Mat4> {
        self.0.iter().find(|l| l.0 == t).map(|l| l.1)
    }
    pub fn put(&mut self, t: Thing, at: Mat4) {
        self.0.retain(|l| l.0 != t);
        self.0.push((t, at));
    }
    pub fn done(&mut self, p: &Push) {
        if p.stays {
            if let Some((t, rel)) = p.along() {
                self.put(t, p.to * rel);
            }
            self.put(p.what, p.to);
        }
    }
    /// The table as it is when moment `i` begins.
    pub fn before(night: &Night, i: usize) -> Laid {
        let mut l = Laid::default();
        // A bowl somebody will look into has to be there.
        if night.script().beats.iter().any(|b| b.texts.iter().any(|t| words(t).any(|w| w == "bowl"))) {
            l.put(Thing::Soup, place(Thing::Soup));
        }
        for n in 0..i.min(night.moments.len()) {
            if let Some((_, p)) = l.push(night, n) {
                l.done(&p);
            }
        }
        l
    }

    /// What is pushed over the table in moment `i`, if something is, and by whom.
    pub fn push(&self, night: &Night, i: usize) -> Option<(Who, Push)> {
        let script = night.script();
        match &night.moments[i].what {
            Event::Shown { by, item } => {
                let mut what = script.items.get(*item).map(thing).unwrap_or(Thing::Sheet);
                let mut under = None;
                // Papers go on the table before the words. What these are about is there too, on top of the paper.
                let words = night.moments[i + 1..].iter().take(3).find_map(|m| match &m.what {
                    Event::Said { by: who, pieces, .. } if who == by => Some(pieces),
                    _ => None,
                });
                let about = |t| words.is_some_and(|w| w.iter().any(|p| named(&p.words, *by).contains(&t)));
                if what == Thing::Sheet && about(Thing::Shoes) {
                    (what, under) = (Thing::Shoes, Some(what));
                }
                let from = self.at(what);
                // Shown again: it only comes a little closer.
                let near = Mat4::from_translation(Vec3::Z * 2.0) * place(what);
                let to = if from.is_some() { near } else { place(what) };
                Some((*by, Push { what, from, to, under, stays: true }))
            }
            Event::Said { by, pieces, .. } => {
                let here = |w: &str| w.contains("There's bread") || w.contains("some bread");
                let some = pieces.iter().any(|p| here(&p.words)) && self.at(Thing::Bread).is_none();
                let to = place(Thing::Bread);
                some.then_some((*by, Push { what: Thing::Bread, from: None, to, under: None, stays: true }))
            }
            Event::Did { beat, who, text } if word(&script.beats[*beat].does, *who, text) == "slide" => {
                // Does the paper come only now?
                if matches!(night.moments.get(i + 1).map(|m| &m.what), Some(Event::Shown { by, .. }) if by == who) {
                    return None;
                }
                let cups = [Thing::ChippedCup, Thing::Water];
                let there = |t: Thing| if cups.contains(&t) { Some(place(t)) } else { self.at(t) };
                let newest = self.0.iter().rfind(|l| l.0 != Thing::Soup).map(|l| l.0);
                let what = named(text, *who).into_iter().find(|t| there(*t).is_some()).or(newest);
                let Some(what) = what else { return Some((*who, Push::default())) };
                let from = there(what);
                let other = if *who == Who::Prisoner { Who::Inspector } else { Who::Prisoner };
                let turn = Mat4::from_quat(place(what).to_scale_rotation_translation().1);
                let at = from.unwrap().w_axis.truncate();
                let by = |d: Vec3| Mat4::from_translation(at + d) * turn;
                if cups.contains(&what) {
                    // A cup is somebody's. It is put back.
                    let side = if *who == Who::Prisoner { 1.0 } else { -1.0 };
                    let d =
                        if text.contains("to you") { vec3(4.5 * side, 0.0, 15.0) } else { vec3(3.0 * side, 0.0, 7.0) };
                    return Some((*who, Push { what, from, to: by(d), under: None, stays: false }));
                }
                // Across to the other one, or closer to whoever pulls it.
                let other = if text.contains(" pulls ") { *who } else { other };
                let to = if text.contains("away from you") { by(vec3(0.0, 0.0, -7.0)) } else { given(what, other) };
                Some((*who, Push { what, from, to, under: None, stays: true }))
            }
            _ => None,
        }
    }
}
