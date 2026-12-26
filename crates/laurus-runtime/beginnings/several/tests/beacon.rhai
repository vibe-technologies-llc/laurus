fn two_who_walk_onto_the_plates_light_the_beacon() {
    let friend = joins();

    claim_equal(find("light").lamp.lumens, 0.0);

    stick("walk", 0.0, 1.0);
    as_player(friend) {
        stick("walk", 0.0, 1.0);
    }
    wait_until(find("someone-1").place.at.z < -1.8, 8.0);
    stick("walk", 0.0, 0.0);
    as_player(friend) {
        stick("walk", 0.0, 0.0);
    }
    wait(0.5);

    claim(find("light").lamp.lumens > 0.0);
}

fn one_alone_lights_it_with_the_crate_on_the_other_plate() {
    wait(0.5);
    let pushed = find("crate");
    pushed.place.at = vec(2.0, 0.5, -2.0);
    let walker = find("someone-1");
    walker.place.at = vec(-2.0, 0.05, -2.0);

    wait_until(find("light").lamp.lumens > 0.0, 3.0);
}

fn the_menu_opens_and_says_how_hosting_stands() {
    wait(0.2);

    claim(!find("menu").panel.shown);

    tap("menu");
    claim(find("menu").panel.shown);

    click(find("host"));
    wait(0.5);

    claim(!find("menu").panel.shown);
    claim(find("status").words.says.contains("not-to-be-had"));
}
