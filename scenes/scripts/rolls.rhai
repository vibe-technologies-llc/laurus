const NEWTON_METRES = 25.0;
const SECONDS_DRIVEN = 0.6;

let since = 0.0;

fn each_step(seconds) {
    since += seconds;

    if since < SECONDS_DRIVEN {
        twist(me, vec(NEWTON_METRES * seconds, 0.0, 0.0));
    }
}
