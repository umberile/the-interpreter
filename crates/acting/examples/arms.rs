use glam::*;
use interp_acting::body::*;
use interp_acting::hold::*;
use interp_acting::look::*;
use interp_sim::Who;
fn main() {
    for who in [Who::Prisoner, Who::Inspector] {
        let p = Person::new(who);
        let l = mood(who, Mood::Patience);
        let q = l.pose(who, [0.; 2], interp_stage::cast::NEUTRAL.arm);
        let solid = Solid::new(&p, &q);
        println!("{who:?} trunk");
        for y in [6.0, 3.0, 0.0, -4.0, -8.0, -12.0] {
            for z in [8.0, 11.0, 14.0, 17.0, 20.0f32] {
                print!(" y{y} z{z}:");
                for x in [0.0, 7.0, 14.0, 20.0] {
                    print!(" {:.1}", solid.trunk(vec3(x, y, z)));
                }
            }
            println!();
        }
    }
}
