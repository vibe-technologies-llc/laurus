let bright = 4000.0;

fn begins() {
    asks_for_players(2);
}

fn is_on(plate, thing) {
    let from = thing.place.at - plate.place.at;

    from.x * from.x + from.z * from.z < 0.5
}

fn each_step(seconds) {
    if joined() {
        return;
    }

    let things = [find("someone-1"), find("someone-2"), find("crate")];
    let held = 0;

    for plate in [find("plate-1"), find("plate-2")] {
        for thing in things {
            if is_on(plate, thing) {
                held += 1;
                break;
            }
        }
    }

    let lumens = if held == 2 { bright } else { 0.0 };

    if me.lamp.lumens != lumens {
        me.lamp.lumens = lumens;
    }
}
