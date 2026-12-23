let gone = 0.0;

fn begins() {
    draw_words(vec(-3.2, 0, -7), "it began here", vec(0.4, 0.9, 1), 20.0);
}

fn each_step(seconds) {
    gone += seconds;

    let turns = gone * 40.0;
    let ahead = toward_a_bearing(turns);
    let met = ray(vec(-3.0, 1.0, -6.0), ahead, 8.0);
    let ends = if met == () { vec(-3.0, 1.0, -6.0) + ahead * 8.0 } else { met.at };

    draw_line(vec(-3.0, 1.0, -6.0), ends);
    watch("bearing", turns % 360.0);
    watch("meets", if met == () { "nothing" } else { met.entity });
}

fn each_frame(seconds) {
    draw_box(find("box"), vec(1, 1, 1) * 2.1, vec(0.2, 1, 0.3), 0);
    draw_ball(find("ball"), 0.9);
    draw_words(find("ball"), "a ball");
    draw_line(vec(-4, 0.6, -11), vec(4, 0.6, -11), vec(1, 0.15, 0.1), 0);
    draw_words(vec(0, 0.6, -11), "behind the box");
}

fn toward_a_bearing(degrees) {
    vec(degrees.to_radians().sin(), 0, -degrees.to_radians().cos())
}
