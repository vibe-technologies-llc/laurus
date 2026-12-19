let quietest = 0.4;

fn touches(other) {
    let hits = velocity(me).length();

    if hits > quietest {
        play("sounds/tap.ogg", stands_at(me), -14.0 + 20.0 * log(hits) / log(10.0));
    }
}
