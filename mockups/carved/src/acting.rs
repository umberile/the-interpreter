//! What the figures do: named states, each only a set of parameters.
use crate::face::S::{self, *};
use crate::hand::pose;
use crate::head::Who;
use crate::rig::*;
use glam::Vec3;

pub const STATES: [&str; 6] = ["fear", "doubt", "patience", "anger", "grief", "relief"];

fn set(p: &mut Params, f: &[(S, f32)]) {
    for (s, w) in f {
        p.face[*s as usize] = *w;
    }
}
fn hands(p: &mut Params, l: usize, r: usize) {
    p.hand = [[0.0; crate::hand::POSES]; 2];
    p.hand[0][l] = 1.0;
    p.hand[1][r] = 1.0;
}

/// The moment in the main picture.
pub fn main_pose(b: &Build) -> Params {
    let mut p = b.bind();
    set(&mut p, &[(Closed, 1.0)]);
    match b.who {
        Who::Prisoner => {
            // wants to be small: chin in, shoulders at his ears, only the eyes dare to go to her
            p.pitch = 9.0;
            p.yaw = -4.0;
            p.roll = 2.0;
            p.shoulder = [2.6, 3.4];
            p.round = [1.5, 1.5];
            p.gaze = [14.0, 14.0];
            p.lid = [0.80, 0.76];
            p.low = [0.62, 0.60];
            p.lid_roll = -8.0;
            set(&mut p, &[(BrowInL, 0.95), (BrowInR, 0.80), (FrownL, 0.25), (FrownR, 0.32), (Press, 0.7), (DnL, 0.42), (DnR, 0.36), (Chin, 0.45), (Nostril, 0.5)]);
            hands(&mut p, pose::GRIP, pose::HELD);
        }
        Who::Inspector => {
            // has all night: still, head a little to one side, looking at him over the glasses
            p.roll = 6.0;
            p.pitch = 4.0;
            p.yaw = 2.0;
            p.gaze = [-13.0, 3.0];
            p.lid = [0.40, 0.36];
            p.low = [0.34, 0.34];
            p.lid_roll = -5.0;
            set(&mut p, &[(BrowOutL, 0.55), (BrowInL, 0.2), (BrowInR, 0.12), (FrownR, 0.15), (Press, 0.5), (DnR, 0.3), (DnL, 0.12), (CheekL, 0.3), (CheekR, 0.3)]);
            hands(&mut p, pose::FLAT, pose::PENCIL);
        }
    }
    p
}

/// Puts one hand somewhere else on the table: wrist in character space (cm) and its rotation.
fn lay(b: &Build, p: &mut Params, s: usize, at: [f32; 3], rot: [f32; 3]) {
    p.wrist[s] = Vec3::from_array(at) - b.wrist[s];
    p.wrist_rot[s] = Vec3::from_array(rot) - b.wrist_rot[s];
}

/// The expression sheet. Every line below is numbers in `Params`; no mesh or shader changes.
pub fn state(b: &Build, name: &str) -> Params {
    let mut p = b.bind();
    set(&mut p, &[(Closed, 1.0)]);
    let him = b.who == Who::Prisoner;
    match (him, name) {
        (true, "fear") => {
            (p.lean, p.pitch, p.yaw, p.roll) = (-5.0, -1.0, -8.0, 3.0);
            (p.shoulder, p.round, p.breath) = ([4.0, 4.4], [1.0, 1.0], 1.0);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([15.0, 2.0], [0.97, 0.90], [0.74, 0.70], -6.0);
            set(&mut p, &[(Closed, 0.1), (Jaw, 0.20), (BrowInL, 1.0), (BrowInR, 1.0), (BrowOutL, 0.55), (BrowOutR, 0.45), (FrownL, 0.35), (FrownR, 0.35), (DnL, 0.6), (DnR, 0.6), (Wide, 0.35), (Nostril, 0.8)]);
            hands(&mut p, pose::TENSE, pose::TENSE);
            lay(b, &mut p, 0, [11.0, 4.4, 21.0], [-6.0, -24.0, 0.0]);
            lay(b, &mut p, 1, [-9.0, 4.4, 22.0], [-6.0, 30.0, 0.0]);
        }
        (true, "doubt") => {
            (p.lean, p.pitch, p.yaw, p.roll) = (-1.0, 4.0, -13.0, -7.0);
            (p.shoulder, p.round) = ([0.0, 1.8], [0.5, 0.5]);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([19.0, 2.0], [0.62, 0.44], [0.40, 0.30], -2.0);
            set(&mut p, &[(BrowInL, 0.35), (BrowOutL, 1.0), (BrowOutR, -0.2), (FrownR, 0.95), (FrownL, 0.1), (Press, 0.55), (UpR, 0.40), (DnL, 0.45), (CheekR, 0.5), (Chin, 0.3)]);
            hands(&mut p, pose::OPEN, pose::HELD);
            lay(b, &mut p, 0, [11.5, 4.0, 22.0], [-4.0, -14.0, -62.0]);
            lay(b, &mut p, 1, [-6.5, 3.6, 21.0], [2.0, 44.0, -4.0]);
        }
        (true, "patience") => {
            (p.lean, p.pitch, p.yaw) = (2.0, 2.0, 4.0);
            (p.shoulder, p.round) = ([-0.6, -0.4], [0.5, 0.5]);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([6.0, 1.0], [0.52, 0.50], [0.40, 0.40], -6.0);
            set(&mut p, &[(BrowInL, 0.15), (BrowInR, 0.10), (UpL, 0.12), (UpR, 0.08), (Press, 0.15)]);
            hands(&mut p, pose::RELAX, pose::RELAX);
            lay(b, &mut p, 0, [5.0, 7.3, 21.0], [6.0, -50.0, 0.0]);
            lay(b, &mut p, 1, [-6.0, 3.2, 21.6], [0.0, 52.0, 0.0]);
        }
        (true, "anger") => {
            (p.lean, p.pitch, p.yaw, p.roll) = (9.0, 6.0, 8.0, -2.0);
            (p.shoulder, p.round) = ([1.6, 2.0], [2.0, 2.0]);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([6.0, 9.0], [0.66, 0.66], [0.26, 0.26], 9.0);
            set(&mut p, &[(Closed, 0.1), (Jaw, 0.15), (FrownL, 1.0), (FrownR, 1.0), (BrowOutL, 0.45), (BrowOutR, 0.35), (BrowInL, -0.35), (BrowInR, -0.35), (Sneer, 0.85), (Nostril, 1.0), (DnL, 0.75), (DnR, 0.75), (CheekL, 0.55), (CheekR, 0.55)]);
            hands(&mut p, pose::FIST, pose::FIST);
            lay(b, &mut p, 0, [15.0, 4.6, 22.0], [0.0, -20.0, -24.0]);
            lay(b, &mut p, 1, [-10.0, 5.2, 23.0], [4.0, 40.0, 58.0]);
        }
        (true, "grief") => {
            (p.lean, p.pitch, p.yaw, p.roll) = (7.0, 15.0, -8.0, 7.0);
            (p.shoulder, p.round) = ([-1.6, -1.0], [2.5, 2.5]);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([3.0, -12.0], [0.40, 0.36], [0.22, 0.22], -13.0);
            set(&mut p, &[(Closed, 0.75), (BrowInL, 1.0), (BrowInR, 1.0), (BrowOutL, -0.4), (BrowOutR, -0.4), (FrownL, 0.55), (FrownR, 0.55), (DnL, 1.0), (DnR, 1.0), (Chin, 0.9), (CheekL, 0.45), (CheekR, 0.45), (Narrow, 0.2)]);
            hands(&mut p, pose::HELD, pose::RELAX);
            lay(b, &mut p, 0, [6.0, 3.4, 23.0], [0.0, -38.0, -12.0]);
            lay(b, &mut p, 1, [-6.5, 3.2, 22.0], [0.0, 26.0, 76.0]);
        }
        (true, _) => {
            // relief: the breath he has been holding goes out
            (p.lean, p.pitch, p.yaw, p.roll) = (-3.0, -11.0, 2.0, -4.0);
            (p.shoulder, p.round, p.breath) = ([-2.2, -2.0], [-0.5, -0.5], 0.6);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([4.0, -4.0], [0.0, 0.0], [0.06, 0.06], -3.0);
            p.blink = 1.0;
            set(&mut p, &[(Closed, 0.2), (Jaw, 0.20), (BrowInL, 0.60), (BrowInR, 0.55), (BrowOutL, 0.15), (UpL, 0.90), (UpR, 0.80), (Wide, 0.25), (CheekL, 0.8), (CheekR, 0.8)]);
            hands(&mut p, pose::OPEN, pose::FLAT);
            lay(b, &mut p, 0, [12.0, 3.4, 22.0], [0.0, -10.0, -40.0]);
            lay(b, &mut p, 1, [-9.0, 2.8, 22.0], [0.0, 24.0, 0.0]);
        }
        (false, "fear") => {
            (p.lean, p.pitch, p.yaw, p.roll) = (-5.0, 1.0, 9.0, -3.0);
            (p.shoulder, p.breath) = ([2.6, 2.6], 1.0);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([-15.0, 2.0], [0.92, 0.88], [0.70, 0.68], -5.0);
            set(&mut p, &[(Closed, 0.1), (Jaw, 0.14), (BrowInL, 1.0), (BrowInR, 1.0), (BrowOutL, 0.7), (BrowOutR, 0.7), (FrownL, 0.3), (FrownR, 0.3), (DnL, 0.45), (DnR, 0.45), (Nostril, 0.6)]);
            hands(&mut p, pose::TENSE, pose::HELD);
            lay(b, &mut p, 0, [9.0, 3.9, 20.0], [-4.0, -30.0, 0.0]);
            lay(b, &mut p, 1, [-9.0, 3.2, 21.0], [0.0, 34.0, 10.0]);
        }
        (false, "doubt") => {
            (p.pitch, p.yaw, p.roll) = (5.0, 11.0, 9.0);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([-16.0, 6.0], [0.70, 0.42], [0.36, 0.26], -1.0);
            set(&mut p, &[(BrowOutL, 1.0), (BrowInL, 0.5), (FrownR, 0.85), (BrowOutR, -0.2), (Press, 0.7), (UpL, 0.45), (DnR, 0.45), (CheekL, 0.45)]);
            hands(&mut p, pose::FLAT, pose::PENCIL);
            lay(b, &mut p, 0, [12.0, 2.4, 19.0], [0.0, -40.0, 0.0]);
        }
        (false, "patience") => {
            (p.pitch, p.yaw, p.roll) = (3.0, -2.0, 2.0);
            p.shoulder = [-0.6, -0.6];
            (p.gaze, p.lid, p.low, p.lid_roll) = ([-6.0, 2.0], [0.46, 0.44], [0.38, 0.38], -5.0);
            set(&mut p, &[(UpL, 0.22), (UpR, 0.18), (Press, 0.25), (BrowOutL, 0.15), (BrowOutR, 0.15), (CheekL, 0.2), (CheekR, 0.2)]);
            hands(&mut p, pose::RELAX, pose::RELAX);
            lay(b, &mut p, 0, [6.5, 5.6, 20.0], [6.0, -58.0, 0.0]);
            lay(b, &mut p, 1, [-6.0, 2.6, 21.0], [0.0, 56.0, 0.0]);
        }
        (false, "anger") => {
            (p.lean, p.pitch, p.yaw, p.roll) = (7.0, 7.0, -7.0, 0.0);
            (p.shoulder, p.round) = ([1.0, 1.0], [1.0, 1.0]);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([-6.0, 8.0], [0.62, 0.62], [0.22, 0.22], 9.0);
            set(&mut p, &[(FrownL, 1.0), (FrownR, 1.0), (BrowInL, -0.35), (BrowInR, -0.35), (BrowOutL, 0.55), (BrowOutR, 0.45), (Press, 1.0), (Sneer, 0.45), (Nostril, 0.9), (DnL, 0.7), (DnR, 0.7), (Narrow, 0.25)]);
            hands(&mut p, pose::FIST, pose::FLAT);
            lay(b, &mut p, 0, [10.0, 4.2, 21.0], [4.0, -40.0, -58.0]);
            lay(b, &mut p, 1, [-8.5, 2.3, 23.0], [0.0, 26.0, 0.0]);
        }
        (false, "grief") => {
            (p.lean, p.pitch, p.yaw, p.roll) = (4.0, 13.0, 8.0, -7.0);
            (p.shoulder, p.round) = ([-1.6, -1.6], [1.5, 1.5]);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([-3.0, -12.0], [0.38, 0.38], [0.20, 0.20], -13.0);
            set(&mut p, &[(BrowInL, 1.0), (BrowInR, 1.0), (BrowOutL, -0.3), (BrowOutR, -0.3), (FrownL, 0.45), (FrownR, 0.45), (DnL, 0.9), (DnR, 0.9), (Chin, 0.7), (Press, 0.45), (CheekL, 0.35), (CheekR, 0.35)]);
            hands(&mut p, pose::HELD, pose::GRIP);
            lay(b, &mut p, 0, [6.0, 2.8, 20.0], [0.0, -46.0, 0.0]);
            lay(b, &mut p, 1, [-5.5, 6.0, 19.5], [8.0, 46.0, 0.0]);
        }
        (false, _) => {
            (p.lean, p.pitch, p.yaw, p.roll) = (-2.0, -7.0, -4.0, 5.0);
            (p.shoulder, p.breath) = ([-1.8, -1.8], 0.5);
            (p.gaze, p.lid, p.low, p.lid_roll) = ([-4.0, -4.0], [0.0, 0.0], [0.06, 0.06], -3.0);
            p.blink = 1.0;
            set(&mut p, &[(Closed, 0.55), (Jaw, 0.07), (BrowInL, 0.45), (BrowInR, 0.40), (BrowOutL, 0.2), (UpL, 0.95), (UpR, 0.85), (CheekL, 0.8), (CheekR, 0.8)]);
            hands(&mut p, pose::OPEN, pose::RELAX);
            lay(b, &mut p, 0, [11.0, 3.2, 20.0], [0.0, -22.0, -34.0]);
            lay(b, &mut p, 1, [-7.0, 2.8, 21.0], [0.0, 40.0, 0.0]);
        }
    }
    p
}
