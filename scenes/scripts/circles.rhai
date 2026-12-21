fn each_step(seconds) {
    drive(me, if speed(me) < 8.0 { 0.6 } else { 0.0 }, 0.7, 0.0);
}
