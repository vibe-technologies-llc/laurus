let stands_still_below = 0.4;
let high_when_still = 7.5;
let high_when_running = 9.0;
let high_when_carried = 11.0;
let metres_a_second_at_a_run = 6.0;

fn plays(clip) {
    if this.flipbook.clip != clip { play_frames(this, clip); }
}

fn each_step(seconds) {
    let goes = velocity(me);

    if me.parent != () {
        me.plays("stands");
    } else if !stands(me) {
        me.plays(if goes.y > 0.0 { "leaps" } else { "falls" });
    } else if abs(goes.x) > stands_still_below {
        me.plays("walks");
    } else {
        me.plays("stands");
    }
}

fn each_frame(seconds) {
    let eyes = me.children[0];
    let share = min(abs(velocity(me).x) / metres_a_second_at_a_run, 1.0);
    let on_foot = high_when_still + (high_when_running - high_when_still) * share;
    let wanted = if me.parent == () { on_foot } else { high_when_carried };

    eyes.view.high += (wanted - eyes.view.high) * (1.0 - 0.3 ** seconds);
}
