fn begins() {
    asks("again", "KeyR");
}

fn each_frame(seconds) {
    if pressed("again") && !cutscene_plays(me) {
        let figure = find("figure");

        figure.place.at = vec(-1.3, 0, -6.5);
        figure.place.bearing = 0.0;
        play_cutscene(me);
    }
}

fn told(what, with_it) {
    print(`the fire ${what} him`);
}

fn ends(what) {
    print(`${what.id} is over; R plays it again`);
}
