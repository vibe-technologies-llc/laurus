use laurus_scene::{Id, Known, Lamp};

use super::waiting::Playing;

const EASES: &str = r#"let heard = 0;
let at_the_end = 0.0;

fn begins() {
    me.lamp = #{ lumens: 0.0 };
    me.ease("lamp.lumens", 1000.0, 2.0, "linear");
}

fn told(what, with_it) {
    if what == "eased" && with_it.of == me {
        heard += 1;
    }
}
"#;

fn lumens(playing: &Playing) -> f32 {
    let held = Id::new("box").expect("an id");
    let entity = playing
        .game
        .world
        .resource::<Known>()
        .entity(&held)
        .expect("it is there");

    playing
        .game
        .world
        .get::<Lamp>(entity)
        .expect("a lamp")
        .lumens
}

#[test]
fn what_eases_midway_in_a_save_goes_on_from_there_and_is_heard_of_once() {
    let through = Playing::begun(None, EASES).plays(10);
    let save = Playing::begun(None, EASES).plays(10).saves();
    let back = Playing::begun(Some(&save), EASES).plays(0);

    assert_eq!(lumens(&back), lumens(&through));
    assert!(lumens(&back) > 0.0 && lumens(&back) < 1000.0);

    let through = through.plays(15);
    let back = back.plays(15);

    assert_eq!(lumens(&back), 1000.0);
    assert_eq!(lumens(&through), 1000.0);
    assert_eq!(back.keeps("heard"), through.keeps("heard"));
    assert_eq!(back.keeps("heard"), laurus_script::Said::Count(1));
}
