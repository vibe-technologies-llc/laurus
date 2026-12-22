let since = 0.0;
let has_thrown = false;

fn begins() {
    asks("throw", "KeyG, PadRightShoulder");
}

fn each_step(seconds) {
    since += seconds;

    if !has_thrown && since >= 1.0 {
        has_thrown = true;
        throw_from(vec(-0.6, 1.5, 0.0), vec(14.0, 1.0, 0.0));
    }

    if pressed("throw") {
        throw_from(vec(-5.0, 1.5, 0.0), vec(12.0, 3.0, 0.0));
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
