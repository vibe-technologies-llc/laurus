fn walking_right_takes_the_first_coin() {
    wait(0.5);
    stick("walk", 1.0, 0.0);
    wait_until(find("coin-1") == (), 3.0);
    wait(0.2);

    claim_equal(find("score").words.says, "Coins: 1 of 3");
}

fn a_leap_reaches_the_coin_on_the_ledge() {
    wait(0.5);
    let runner = find("runner");
    runner.place.at = vec(4.0, 0.02, 0.0);
    wait(0.5);
    tap("leap");

    wait_until(find("coin-2") == (), 3.0);
}

fn a_fall_into_the_gap_sets_the_runner_back() {
    wait(0.5);
    let runner = find("runner");
    runner.place.at = vec(10.0, 0.5, 0.0);

    wait_until(find("runner").place.at.x < 0.0, 5.0);
}

fn the_flag_asks_for_every_coin() {
    wait(0.5);
    let runner = find("runner");
    runner.place.at = vec(17.0, 0.02, 0.0);
    wait(0.5);

    claim_equal(find("score").words.says, "The flag waits: 0 of 3 coins");
}
