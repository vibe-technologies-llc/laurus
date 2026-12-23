let strikes_after = 0.6;
let health = 100.0;
let ammunition = 12;
let cooling = 0.0;
let waited = 0.0;
let struck = 0;
let by_hand = false;

fn begins() {
    let points = find("compass-points");
    let named = ["W", "NW", "N", "NE", "E", "SE", "S", "SW"];

    for at in 0..13 {
        let look = if at % 2 == 0 { "look/quarter" } else { "look/point" };

        bring("point.toml", points, #{ mark: #{
            wears: #{ style: look },
            panel: #{ rank: at },
            words: #{ says: named[at % 8] },
        } });
    }

    asks("strike", "KeyF, PadWest");
}

fn each_frame(seconds) {
    let bearing = (faces(find("eyes")).bearing() + 360.0) % 360.0;
    let points = find("compass-points");

    points.scrolls.at = 60.0 + bearing * 120.0 / 45.0;
}

fn each_step(seconds) {
    waited += seconds;
    cooling = max(cooling - seconds, 0.0);

    if cooling > 0.0 { return; }

    if ammunition == 0 { ammunition = 12; }
    if health < 20.0 { health = 100.0; }
    if pressed("strike") { by_hand = true; }

    if pressed("strike") || (!by_hand && waited >= strikes_after) {
        let is_hard = struck % 4 == 3;

        strikes(find("eyes"), find("figure"), is_hard);

        struck += 1;
        ammunition -= 1;
        health -= if is_hard { 16.0 } else { 6.0 };
        cooling = 1.0;
        waited = 0.0;
    }
}

fn strikes(eyes, figure, is_hard) {
    let chest = stands_at(figure) + vec(0.0, 1.35, 0.1);
    let ahead = (chest - stands_at(eyes)).flat().normalized();
    let newton_seconds = if is_hard { 130.0 } else { 20.0 };

    strike(figure, chest, ahead * newton_seconds);

    jolt(if is_hard { 0.7 } else { 0.15 }, chest, 12.0);

    if is_hard { slow_down(0.0, 0.06, 0.0); }

    rises(chest + vec(random(-0.3, 0.3), 0.1, 0.0), is_hard);
}

fn rises(at, is_hard) {
    let points = if is_hard { random(80, 120) } else { random(18, 32) };
    let look = if is_hard { "look/struck-hard" } else { "look/struck" };

    let number = bring("struck.toml", at, #{ number: #{
        wears: #{ style: look },
        words: #{ says: `${points.round().to_int()}` },
    } });

    number.slide(0.0, -110.0, 0.9, "out");
    number.fade(0.0, 0.9, "in");
    number.goes_once_eased();
}
