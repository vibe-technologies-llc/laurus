let walker = "";
let clip = "walk";
let to = "";
let most = 2.0;
let through = false;
let begins_at = 1.0;
let seconds_of_a_round = 6.0;
let gone = 0.0;
let has_gone = false;
let from = ();

fn each_step(seconds) {
    let body = find(walker);

    if from == () {
        from = body.place.at;
    }

    gone += seconds;

    if !has_gone && gone >= begins_at {
        has_gone = true;

        let lands = land(me, clip, find(to));

        lands.landing.most = most;
        lands.landing.through = through;
    }

    if gone >= seconds_of_a_round {
        gone = 0.0;
        has_gone = false;
        body.place.at = from;
        body.place.bearing = 0.0;
    }
}

fn told(what, with_it) {
    if what == "landed" || what == "landing cut short" || what == "cannot land" {
        me.motion.clip = "stand";
        me.motion.plays = true;
        me.motion.loops = true;
    }
}
