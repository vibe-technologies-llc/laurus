let sways = 8.0;
let seconds_to_and_fro = 2.2;
let flickers = 0.18;

let lumens = ();
let dims_to = 1.0;
let shines = 1.0;
let begins_at = 0.0;

fn begins() {
    let lantern = me.children[0];

    lumens = lantern.lamp.lumens;
    begins_at = random(0, 360);
}

fn each_frame(seconds) {
    let turned = begins_at + seconds_since_the_start() * 360.0 / seconds_to_and_fro;
    let lantern = me.children[0];

    me.place.pitch = sin(turned.to_radians()) * sways;
    me.place.roll = cos((turned * 0.37).to_radians()) * sways * 0.4;

    if random() < seconds * 9.0 {
        dims_to = 1.0 - random() * flickers;
    }

    shines += (dims_to - shines) * min(seconds * 14.0, 1.0);
    lantern.lamp.lumens = lumens * shines;
}
