//! How they sit when nothing happens: where the hands lie in each state, two or three ways each.

use crate::hold::*;
use crate::shape::*;
use interp_sim::Who;

/// Both hands lying somewhere. If one lies on the other, the upper one has another place to go to when the
/// lower one is needed elsewhere.
#[derive(Clone, Copy, Debug)]
pub struct Sit {
    pub name: &'static str,
    /// Far, near.
    pub hands: [Hold; 2],
    /// Which one lies on the other.
    pub over: Option<usize>,
    /// Where each lies when the other is busy.
    pub alone: [Hold; 2],
    /// Needs the pencil in the far hand.
    pub pencil: bool,
    /// How far the fingers arch when they close.
    pub arch: [f32; 2],
}

use On::*;
fn w(at: [f32; 3], f: [f32; 3], b: [f32; 3], p: interp_stage::hand::HandPose) -> Hold {
    hold(Room, By::Wrist, at, f, b, p)
}

/// The ways to sit, for the person on the left. Room space.
pub fn sits(who: Who) -> Vec<Sit> {
    let mut v = vec![];
    if who == Who::Prisoner {
        let far = w([-20.0, 4.4, 5.0], [-0.55, -0.10, 0.82], [0.05, 1.0, 0.15], RELAX);
        let near = w([-41.0, 4.4, 15.0], [0.95, -0.12, 0.28], [0.0, 1.0, 0.2], REST);
        let alone = [far, near];
        let s = |name, a, b, over, arch| Sit { name, hands: [a, b], over, alone, pencil: false, arch };
        v.push(s(
            "one hand on the other",
            w([-24.5, 6.6, 9.0], [-0.90, -0.12, 0.40], [0.0, 1.0, 0.15], DRAPE),
            w([-38.0, 3.8, 14.0], [0.98, -0.05, 0.10], [0.0, 1.0, 0.15], RELAX),
            Some(0),
            [0.0, 0.0],
        ));
        v.push(s("apart", far, near, None, [0.0, 0.7]));
        v.push(s(
            "holding himself by the wrist",
            w([-31.8, 9.2, 2.6], [-0.44, -0.12, 0.90], [0.0, 1.0, 0.18], GRIPPING),
            w([-36.6, 4.5, 12.6], [0.98, -0.03, 0.10], [-0.05, 0.62, 0.78], FIST),
            Some(0),
            [0.35, 0.0],
        ));
        v.push(s(
            "hands close to him",
            w([-23.5, 4.4, 2.0], [-0.80, -0.08, 0.55], [0.0, 1.0, 0.15], RELAX),
            w([-38.0, 4.2, 8.5], [0.90, -0.08, 0.30], [0.0, 1.0, 0.2], CLAW),
            None,
            [0.3, 0.7],
        ));
        v.push(s(
            "fists",
            w([-15.0, 4.6, 5.0], [-0.72, -0.04, 0.70], [-0.10, 0.95, 0.10], FIST),
            w([-40.0, 4.6, 14.0], [0.96, -0.04, 0.26], [0.0, 0.92, 0.38], FIST),
            None,
            [0.0, 0.0],
        ));
        v.push(s(
            "folded over them",
            w([-29.0, 7.6, 7.0], [-0.62, -0.16, 0.76], [0.0, 1.0, 0.18], GRIPPING),
            w([-36.0, 4.6, 13.0], [0.98, -0.03, 0.10], [-0.05, 0.62, 0.78], FIST),
            Some(0),
            [0.1, 0.0],
        ));
        v.push(s(
            "open",
            w([-15.0, 4.0, 4.0], [-0.55, -0.06, 0.80], [0.0, 1.0, 0.1], FLAT),
            w([-44.0, 4.0, 15.0], [0.92, -0.06, 0.38], [0.0, 1.0, 0.1], FLAT),
            None,
            [0.0, 0.0],
        ));
    } else {
        // Room space turned round: x runs from her side towards his. Far is the hand that writes.
        let pad = crate::room::turned(crate::room::pad_at(1.4)).to_array();
        let write = hold(Room, By::Pencil, pad, [0.86, -0.20, 0.46], [-0.10, 0.62, -0.78], PENCIL);
        let near = w([-46.0, 3.6, 13.5], [0.97, -0.10, 0.10], [-0.02, 0.97, 0.22], REST);
        let laid = w([-26.0, 3.8, 1.5], [0.42, -0.06, 0.90], [0.0, 1.0, 0.1], RELAX);
        let s = |name, a, b, over, arch, pencil| Sit {
            name,
            hands: [a, b],
            over,
            alone: [if pencil { a } else { laid }, near],
            pencil,
            arch,
        };
        v.push(s(
            "one hand over the other",
            w([-26.0, 3.8, 1.5], [0.42, -0.06, 0.90], [0.0, 1.0, 0.1], RELAX),
            w([-40.0, 6.0, 9.0], [0.93, -0.14, 0.20], [0.0, 1.0, 0.2], DRAPE),
            Some(1),
            [0.0, 0.0],
            false,
        ));
        v.push(s("ready to write", write, near, None, [0.0, 0.0], true));
        v.push(s(
            "the pencil off the page",
            hold(Room, By::Pencil, [pad[0] - 1.5, 7.0, pad[2] - 1.0], [0.70, 0.35, 0.50], [-0.25, 0.55, -0.75], PENCIL),
            w([-44.0, 3.6, 13.0], [0.95, -0.10, 0.25], [-0.02, 0.97, 0.22], REST),
            None,
            [0.0, 0.0],
            true,
        ));
        v.push(s(
            "on her forearms",
            w([-27.5, 4.2, 6.5], [0.86, -0.06, 0.50], [0.0, 1.0, 0.1], RELAX),
            w([-37.5, 6.2, 16.0], [0.96, -0.12, -0.30], [0.0, 1.0, 0.2], DRAPE),
            Some(1),
            [0.0, 0.0],
            false,
        ));
        v.push(s(
            "a fist beside a flat hand",
            w([-25.0, 4.2, 4.0], [0.80, -0.10, 0.55], [0.0, 1.0, 0.1], FLAT),
            w([-42.0, 4.8, 13.0], [0.95, -0.02, 0.20], [-0.05, 0.75, 0.62], FIST),
            None,
            [0.0, 0.0],
            false,
        ));
        v.push(s(
            "her hands holding each other",
            w([-25.0, 4.4, 2.0], [0.30, -0.04, 0.95], [0.5, 0.8, 0.1], FIST),
            w([-38.5, 6.6, 10.0], [0.92, -0.14, 0.24], [0.0, 1.0, 0.2], GRIPPING),
            Some(1),
            [0.0, 0.2],
            false,
        ));
        v.push(s(
            "open",
            w([-26.5, 4.2, 1.0], [0.72, -0.10, 0.66], [0.0, 1.0, 0.1], FLAT),
            w([-44.0, 3.6, 13.0], [0.95, -0.10, 0.25], [-0.02, 0.97, 0.22], REST),
            None,
            [0.0, 0.0],
            false,
        ));
    }
    v
}
