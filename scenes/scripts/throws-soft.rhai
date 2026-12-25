let since = 0.0;
let has_thrown = false;

fn begins() {
    asks("throw", "KeyG, PadRightShoulder");
}

fn each_step(seconds) {
    since += seconds;

    if !has_thrown && since >= 1.5 {
        has_thrown = true;
        throw_from(vec(-0.4, 1.3, 2.6), vec(-2.2, 0.2, -9.0));
    }

    if pressed("throw") {
        throw_from(stands_at(me) + faces(me) * 0.6, faces(me) * 10.0);
    }
}

fn throw_from(at, velocity) {
    let ball = make();

    ball.place = #{ at: at, scale: 0.24 };
    ball.solid = #{ shape: "ball" };
    ball.body = #{ kilograms: 4.0 };
    ball.model = #{ file: "models/ball.glb" };
    set_velocity(ball, velocity);
}
