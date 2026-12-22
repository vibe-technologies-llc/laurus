let course = [
    [1.0, 0.0, 0.0],
    [2.5, 1.4, 0.0],
    [2.0, 1.4, 60.0],
    [3.0, 1.4, -45.0],
    [2.0, 3.0, 0.0],
    [0.6, 3.0, 150.0],
    [1.5, 3.0, 0.0],
    [2.0, 1.4, 0.0],
    [2.0, 0.0, 0.0],
    [1.2, 0.0, 150.0],
    [1.0, 0.0, 0.0],
    [2.5, 0.8, 0.0],
    [1.5, 0.0, 0.0]
];
let leg = 0;
let since = 0.0;
let heading = 0.0;
let faces_to = 0.0;
let is_led = false;
let to_the_eye = vec(3.4, 1.5, 2.6);

fn begins() {
    asks(
        "roam",
        "KeyA, PadLeftStickLeft",
        "KeyD, PadLeftStickRight",
        "KeyS, PadLeftStickDown",
        "KeyW, PadLeftStickUp"
    );
    asks("hurry", "ShiftLeft, PadLeftStick");
}

fn each_step(seconds) {
    let pushed = toward("roam");
    let pace = 0.0;

    is_led = is_led || pushed.length() > 0.1;

    if !is_led {
        pace = course[leg][1];
        heading = (heading + course[leg][2] * seconds) % 360.0;
        since += seconds;

        if since >= course[leg][0] {
            since = 0.0;
            leg = (leg + 1) % course.len();
        }
    } else if pushed.length() > 0.1 {
        heading = atan(pushed.x, -pushed.y).to_degrees();
        pace = if held("hurry") { 3.0 } else { 1.4 * min(pushed.length(), 1.0) };
    }

    let by = shorter_way(heading - faces_to);
    let ahead = heading.to_radians();

    faces_to = (faces_to + by * (1.0 - exp(-seconds / me.walker.gathers))) % 360.0;
    me.place.bearing = -faces_to;
    walk(me, vec(sin(ahead), 0.0, cos(ahead)) * pace);
}

fn shorter_way(turn) {
    let turn = turn % 360.0;

    if turn > 180.0 {
        turn - 360.0
    } else if turn < -180.0 {
        turn + 360.0
    } else {
        turn
    }
}

fn each_frame(seconds) {
    let view = find("view");

    view.place.at = stands_at(me) + to_the_eye;
}
