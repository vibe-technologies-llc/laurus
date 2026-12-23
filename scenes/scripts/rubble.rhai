let puffs = [];
let next = 0;

fn begins() {
    let dust = find("dust").particles;

    for nth in 0..8 {
        let puff = make();

        puff.place = #{};
        puff.particles = dust;
        puffs.push(puff);
    }
}

fn told(what, with_it) {
    if what != "strikes" {
        return;
    }

    let puff = puffs[next];

    next = (next + 1) % puffs.len();
    puff.place.at = with_it.at;
    burst(puff, to_int(min(with_it.hard * 0.08, 60.0)));
    play("sounds/tap.ogg", with_it.at, -24.0 + 10.0 * log(with_it.hard / 200.0) / log(10.0));
}
