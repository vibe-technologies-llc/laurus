let first = 1.0;
let every = 8.0;
let waited = 0.0;
let struck = false;

fn begins() {
    asks("strike", "KeyF, PadWest");
}

fn each_step(seconds) {
    waited += seconds;

    let due = if struck { every } else { first };

    if !pressed("strike") && (waited < due || is_limp(me)) {
        return;
    }

    let sideways = random(-40.0, 40.0);

    strike(me, stands_at(me) + vec(0.0, 1.35, 0.1), vec(sideways, 0.0, -130.0));
    waited = 0.0;
    struck = true;
}
