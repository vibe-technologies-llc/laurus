let heading = 0.0;

fn each_step(seconds) {
    heading = (heading + 20.0 * seconds) % 360.0;

    let ahead = heading.to_radians();

    me.place.bearing = -heading;
    walk(me, vec(sin(ahead), 0.0, cos(ahead)) * 1.4);
}
