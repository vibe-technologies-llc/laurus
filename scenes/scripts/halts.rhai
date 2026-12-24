let course = [
    ["stand", 2.0, 0.0, 0.0],
    ["run", 8.0, 6.0, 45.0],
    ["stand", 2.0, 0.0, 0.0],
    ["turn", 1.2, 0.0, 150.0],
    ["stand", 1.0, 0.0, 0.0],
    ["jog", 12.0, 3.2, -30.0],
    ["stand", 2.0, 0.0, 0.0],
    ["turn", 1.2, 0.0, 150.0]
];
let leg = 0;
let since = 0.0;

fn each_step(seconds) {
    let does = course[leg];
    let ahead = to_radians(me.place.bearing);

    me.motion.clip = does[0];
    me.place.bearing = (me.place.bearing + does[3] * seconds) % 360.0;
    walk(me, vec(-sin(ahead), 0.0, cos(ahead)) * does[2]);
    since += seconds;

    if since >= does[1] {
        since = 0.0;
        leg = (leg + 1) % course.len();
    }
}
