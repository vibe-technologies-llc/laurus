fn begins() {
    asks("cut", "KeyC, PadNorth");
}

fn each_step(seconds) {
    if pressed("cut") {
        let eye = stands_at(find("stake-eye"));
        let middle = stands_at(me) + (eye - stands_at(me)) * 0.5;

        part_rope(me, middle);
    }
}
