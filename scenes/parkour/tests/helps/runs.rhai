fn runs() { stick("walk", 0.0, 1.0); }

fn stops() { stick("walk", 0.0, 0.0); }

fn leaps_at(z) {
    runs();
    wait_until(find("runner/body").place.at.z < z, 4.0);
    tap("leap");
}

fn lands_beyond(z) {
    let runner = find("runner/body");

    wait_until(runner.place.at.z < z && doing(runner) == "on foot", 6.0);
}

fn heads_for(way) {
    let bearing = find("runner/eyes").place.bearing.to_radians();
    let ahead = vec(sin(bearing), 0.0, -cos(bearing));
    let right = vec(cos(bearing), 0.0, sin(bearing));

    stick("walk", way.dot(right), way.dot(ahead));
}

fn is_over(by, short_of) {
    let near_enough = 0.35;
    let does = doing(find("runner/body"));

    short_of < near_enough && (by != "leaps" || does == "on foot" || does == "sliding")
}

fn goes(legs) {
    let longest_leg = 6.0;
    let runner = find("runner/body");

    for leg in legs {
        let from = runner.place.at.flat();
        let to = vec(leg[1], 0.0, leg[2]);
        let along = (to - from).normalized();
        let steps = 0;

        if leg[0] == "leaps" { press("leap"); }
        if leg[0] == "slides" { press("crouch"); }

        while !is_over(leg[0], (to - runner.place.at.flat()).dot(along)) {
            heads_for((to - runner.place.at.flat()).normalized());
            wait(0.0);
            steps += 1;
            claim(steps < longest_leg * 60.0);

            if leg[0] == "leaps" { release("leap"); }
        }

        release("leap");
        release("crouch");
    }

    stops();
}
