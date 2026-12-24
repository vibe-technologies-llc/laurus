use "tests/helps/runs.rhai";

fn the_clock_sets_off_at_the_gate() {
    let clock = find("panels/clock").words;

    wait(1.0);
    claim_equal(clock.says, "0:00.00");

    runs();
    wait_until(find("runner/body").place.at.z < -4.5, 4.0);
    wait(0.5);
    claim(clock.says != "0:00.00");
}

fn the_first_gap_is_leapt() {
    let runner = find("runner/body");

    leaps_at(-5.5);
    lands_beyond(-9.0);
    claim_near(runner.place.at.x, 0.0, 0.05);
    claim_near(runner.place.at.y, 0.0, 0.05);
}

fn who_falls_is_put_back_where_they_were() {
    let runner = find("runner/body");
    let stood = runner.place.at;

    stick("walk", 1.0, 0.0);
    wait_until(runner.place.at.y < -6.0, 8.0);
    stops();
    wait_until(runner.place.at.y > -1.0, 4.0);
    wait(0.5);
    claim_near(runner.place.at, stood, 0.1);
}

fn the_quickest_run_is_the_one_that_is_kept() {
    let game = find("game");
    let done = find("panels/done");

    for run in [[45.5, 45.5], [41.25, 41.25], [60.0, 41.25]] {
        tell(game, "off", 10.0);
        tell(game, "home", 10.0 + run[0]);
        wait(0.1);
        claim(done.panel.shown);
        claim_equal(recorded("best"), run[1]);

        tap("again");
        claim(!done.panel.shown);
    }
}

fn the_first_roofs_go_by_as_on_the_tape() {
    let runner = find("runner/body");

    begin_tape("roofs.tape");
    lands_beyond(-9.0);
    claim(runner.place.at.z > -14.0);
    lands_beyond(-34.0);
    claim_near(runner.place.at.x, 0.0, 0.05);
}

fn the_course_is_finished_by_the_way_it_teaches() {
    goes([
        ["runs", 0.0, -5.5], ["leaps", 0.0, -14.0], ["leaps", 0.0, -24.5], ["leaps", 0.0, -35.6],
        ["leaps", 0.0, -40.0], ["runs", 0.0, -61.6], ["leaps", 0.0, -67.2], ["slides", 0.0, -71.0],
        ["runs", 0.0, -72.6], ["slides", 0.0, -76.6], ["runs", 0.0, -80.0], ["slides", 0.0, -89.6],
        ["leaps", 0.0, -101.0], ["runs", 4.0, -102.5], ["leaps", 6.0, -102.5], ["runs", 10.0, -102.5],
        ["leaps", 12.0, -102.5], ["runs", 16.0, -102.5], ["leaps", 18.0, -102.5], ["runs", 22.6, -102.5],
        ["leaps", 26.8, -102.5], ["runs", 26.7, -99.4], ["leaps", 26.6, -90.4], ["runs", 30.3, -83.4],
        ["leaps", 30.4, -74.6], ["runs", 24.6, -64.0], ["leaps", 24.6, -62.0], ["leaps", 24.6, -59.0],
        ["runs", 28.0, -49.4], ["leaps", 28.0, -43.0], ["runs", 28.0, -36.4], ["slides", 28.0, -32.6],
        ["runs", 28.0, -27.0], ["slides", 28.0, -16.4], ["leaps", 28.0, -6.0], ["runs", 28.0, 2.0],
    ]);
    wait_until(find("panels/done").panel.shown, 3.0);
    claim(recorded("best") < 60.0);
}
