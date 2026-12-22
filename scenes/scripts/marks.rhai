let since = 0.0;
let shots = 0;

fn begins() {
    asks("shoot", "MouseLeft, KeyG, PadRightTrigger");
}

fn each_step(seconds) {
    since += seconds;

    if shots < 14 && since >= 0.5 + shots * 0.08 {
        let along = shots / 13.0;

        shots += 1;
        shoot(stands_at(me), vec(-0.4 + along * 0.19, -0.16 + random(-0.08, 0.1), -1.0), 1.5);
    }

    if pressed("shoot") {
        shoot(stands_at(me), faces(me), 2.0);
    }
}

fn shoot(from, toward, how_hard) {
    let met = ray(from, toward, 100.0);

    if met == () {
        return;
    }

    let across = random(0.09, 0.14);
    let mark = leave_mark(met, #{
        picture: "marks/hole.png",
        relief: "marks/hole-normals.png",
        size: vec(across, across, 0.08),
        roughness: 0.9,
        over: 3,
    });

    mark.place.roll = random(0.0, 360.0);

    try {
        let struck = met.entity;

        set_velocity(struck, velocity(struck) + toward * how_hard);
        set_spin(struck, spin(struck) + vec(random(-1.0, 1.0), random(-2.0, 2.0), 0.0) * how_hard);
    } catch {
    }
}
