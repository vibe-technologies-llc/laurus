let most = 8;
let metres_a_second = 9.0;

let thrown = [];

fn begins() {
    asks("throw", "KeyG, PadRightShoulder");
}

fn each_step(seconds) {
    if !pressed("throw") {
        return;
    }

    let eyes = find("eyes");
    let ahead = faces(eyes);
    let light = make();

    light.place.at = stands_at(eyes) + ahead * 0.5;
    light.solid = #{ shape: "ball", size: vec(0.2, 0.2, 0.2), bounce: 0.6 };
    light.body = #{ kilograms: 0.4, drag: 0.1 };
    light.script = #{ file: "scripts/taps.rhai" };
    light.lamp = #{ lumens: 900, kelvin: random(1500, 9000), radius: 0.1 };
    set_velocity(light, ahead * metres_a_second + velocity(me));
    thrown.push(light);

    if thrown.len() > most {
        remove(thrown.shift());
    }
}
