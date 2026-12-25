let scene = "company.toml";

fn one_who_joins_is_seen_to_walk_by_who_hosts() {
    asks_for_players(2);

    let friend = joins("good");
    let stood = find("someone-2").place.at;

    as_player(friend) {
        stick("walk", 0.0, 1.0);
        wait(1.0);
        claim(find("someone-2").place.at.z < stood.z - 1.0);
    }

    wait_until(find("someone-2").place.at.z < stood.z - 1.0, 2.0);
    claim_near(find("someone-1").place.at.z, 4.0, 0.01);
    friend.leaves();
}
