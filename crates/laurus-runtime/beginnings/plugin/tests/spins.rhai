fn has_the_plugin() {
    try {
        find("top").spins;
    } catch {
        pass_over("this laurus does not have the game's plugin: run the tests with the game's own program");
    }
}

fn the_top_turns_by_itself() {
    has_the_plugin();

    let before = find("top").place.bearing;
    wait(1.0);

    claim_near(find("top").place.bearing, before + 45.0, 2.0);
}

fn walking_over_the_plate_makes_it_turn_faster() {
    has_the_plugin();

    wait(0.5);
    stick("walk", 0.0, 1.0);
    wait_until(find("person").place.at.z < 0.0, 5.0);
    stick("walk", 0.0, 0.0);

    claim_equal(find("top").spins.degrees_a_second, 90.0);
}
