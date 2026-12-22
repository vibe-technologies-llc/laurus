let since = 0.0;
let shots = 0;

fn begins() {
    asks("shoot", "MouseLeft, KeyG, PadRightTrigger");
}

fn each_step(seconds) {
    since += seconds;

    if shots < 16 && since >= 0.5 + shots * 0.08 {
        let toward = if shots < 10 {
            vec(-0.45 + shots * 0.055, random(-0.22, -0.02), -1.0)
        } else if shots % 2 == 0 {
            vec(random(0.26, 0.36), random(-0.28, -0.17), -1.0)
        } else {
            vec(random(0.28, 0.34), random(-0.11, -0.04), -1.0)
        };

        shots += 1;
        shoot(stands_at(me), toward, 60.0);
    }

    if pressed("shoot") {
        shoot(stands_at(me), faces(me), 600.0);
    }
}

fn shoot(from, toward, newton_seconds) {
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

    let struck = met.entity;

    if struck.breaks != () {
        strike(struck, met.at, toward * newton_seconds);
    } else if struck.body != () {
        set_velocity(struck, velocity(struck) + toward * 0.3 + vec(0.8, 0.6, 0.0));
        set_spin(struck, spin(struck) + vec(random(-0.5, 0.5), random(-1.0, 1.0), -1.5));
    }
}
