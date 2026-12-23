let opens_sluices_after = 1.0;
let opens_the_door_at = -0.9;
let metres_a_second = 0.5;

let since = 0.0;
let sluices_open = 0.0;
let door_open = 0.0;
let has_let_in = false;
let has_flooded = false;

fn begins() {
    asks("sluices", "KeyF, PadWest");
    asks("door", "KeyG, PadNorth");
}

fn drawn(at, goal, most) {
    at + max(-most, min(most, goal - at))
}

fn each_step(seconds) {
    since += seconds;

    if !has_let_in && since >= opens_sluices_after {
        has_let_in = true;
        sluices_open = 1.0;
    }

    let level = water_level(find("lock"));

    if !has_flooded && level != () && level > opens_the_door_at {
        has_flooded = true;
        sluices_open = 0.0;
        door_open = 1.0;
    }

    if pressed("sluices") {
        sluices_open = 1.0 - sluices_open;
    }

    if pressed("door") {
        door_open = 1.0 - door_open;
    }

    let most = metres_a_second * seconds;

    for name in ["paddle-1", "paddle-2"] {
        let paddle = find(name);

        paddle.place.at.y = drawn(paddle.place.at.y, -1.6 + 0.95 * sluices_open, most);
    }

    let door = find("door");

    door.place.at.y = drawn(door.place.at.y, -2.95 + 2.2 * door_open, most);
}
