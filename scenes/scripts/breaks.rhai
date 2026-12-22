let since = 0.0;
let has_thrown = false;
let has_struck = false;

fn begins() {
    asks("throw", "KeyG, PadRightShoulder");
}

fn each_step(seconds) {
    since += seconds;

    if !has_thrown && since >= 1.0 {
        has_thrown = true;
        throw_from(vec(0.2, 1.7, 4.0), vec(-1.6, 1.4, -15.0));
    }

    if !has_struck && since >= 2.0 {
        has_struck = true;

        let crate_ = find("crate");

        strike(crate_, stands_at(crate_) + vec(0.0, 0.2, 0.5), vec(40.0, 60.0, -260.0));
    }

    if pressed("throw") {
        throw_from(stands_at(me) + faces(me) * 0.6, faces(me) * 14.0);
    }
}

fn throw_from(at, velocity) {
    let ball = make();

    ball.place = #{ at: at, scale: 0.36 };
    ball.solid = #{ shape: "ball" };
    ball.body = #{ kilograms: 150.0 };
    ball.model = #{ file: "models/ball.glb" };
    set_velocity(ball, velocity);
}
