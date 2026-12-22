let stands_still_below = 0.4;
let places = [vec(27.5, -1.0, 0.35), vec(35.0, -4.0, 0.35), vec(21.5, -2.0, 0.35), vec(33.0, -4.0, 0.35)];
let next = 0;

fn plays(clip) {
    if this.flipbook.clip != clip { play_frames(this, clip); }
}

fn each_step(seconds) {
    let goes = velocity(me);

    if crosses_by(me) == "climb" {
        me.plays("walks");
    } else if !stands(me) {
        me.plays(if goes.y > 0.0 { "leaps" } else { "falls" });
    } else if abs(goes.x) > stands_still_below {
        me.plays("walks");
    } else {
        me.plays("stands");
    }
}

fn told(what, with_it) {
    if what == "arrived" {
        next = (next + 1) % places.len();
        go_to(me, places[next]);
    }
}
