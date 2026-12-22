let speed = 6.5;
let radius = 8.0;
let bearing = 0.0;

fn each_step(seconds) {
    bearing = (bearing + to_degrees(speed / radius) * seconds) % 360.0;
    me.place.bearing = bearing;
    walk(me, ahead(bearing) * speed);
}

fn ahead(bearing) {
    let turned = to_radians(bearing);

    vec(-sin(turned), 0.0, cos(turned))
}
