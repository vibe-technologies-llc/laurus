let stands_still_below = 0.3;
let greets_after = 1.5;
let passed = 0.0;
let waves = ();

fn begins() {
    asks("wave", "KeyF, PadWest");
}

fn plays(clip) {
    if this.motion.clip != clip { this.motion.clip = clip; }
}

fn each_step(seconds) {
    let figure = find("figure");

    figure.plays(if abs(velocity(me).x) > stands_still_below { "walks" } else { "stands" });

    let greets = passed < greets_after && passed + seconds >= greets_after;

    passed += seconds;

    if greets || pressed("wave") {
        if waves == () || !exists(waves) {
            waves = play_over(figure, "waves", "near-shoulder");
        }
    }
}
