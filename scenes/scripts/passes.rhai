let gone = 0.0;

fn each_step(seconds) {
    gone += seconds;

    me.place.at = vec(1.6 * sin(gone * 4.0), 1.35, -0.6);
}
