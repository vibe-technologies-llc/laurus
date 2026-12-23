let rises = false;

fn begins() {
    asks("rain", "KeyR, PadSouth");
    asks("team", "KeyT, PadNorth");
    rises = shared_value("rain") < 0.5;
}

fn each_step(seconds) {
    let rain = shared_value("rain");
    let falls = if rises { 0.25 } else { -0.12 };

    if pressed("rain") { rises = !rises; }
    if pressed("team") { set_shared_value("team", vec(random(), random(), random()) * 0.7); }

    if rises && rain < 1.0 || !rises && rain > 0.0 {
        set_shared_value("rain", rain + falls * seconds);
    }
}
