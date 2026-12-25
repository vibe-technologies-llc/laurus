let is_through = false;

fn each_step(seconds) {
    if !joined() && !is_through && me.place.at.z < -1.0 {
        is_through = true;
        tell(find("tally"), "through");
    }
}
