let lowest_seen = -4.0;

fn each_step(seconds) {
    if me.place.at.y < lowest_seen {
        me.place.at = vec(-3.0, 0.02, 0.0);
    }
}
