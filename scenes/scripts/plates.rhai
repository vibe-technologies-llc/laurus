let closed_at = 1.0;
let open_at = 3.1;
let metres_a_second = 2.0;

fn begins() {
    asks_for_players(2);
}

fn is_on(plate, thing) {
    let from = thing.place.at - plate.place.at;

    from.x * from.x + from.z * from.z < 0.64
}

fn is_under(gate, thing) {
    let from = thing.place.at - gate.place.at;

    from.x.abs() < 0.8 && from.z.abs() < 0.6
}

fn each_step(seconds) {
    if joined() {
        return;
    }

    let things = [find("someone-1"), find("someone-2"), find("crate")];
    let plates = [find("near-plate"), find("far-plate")];
    let is_held = false;

    for thing in things {
        for plate in plates {
            is_held = is_held || is_on(plate, thing);
        }

        is_held = is_held || is_under(me, thing);
    }

    let at = me.place.at;
    let wanted = if is_held { open_at } else { closed_at };
    let step = metres_a_second * seconds;

    at.y += max(-step, min(step, wanted - at.y));

    if at.y != me.place.at.y {
        me.place.at = at;
    }
}
