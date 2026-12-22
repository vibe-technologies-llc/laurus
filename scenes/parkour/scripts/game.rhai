let clock = 0.0;
let set_off = 0.0;
let best = 0.0;
let is_timed = false;
let is_home = false;
let reached = 0;
let falls = 0;
let hints = 0;
let sea = -11.5;

fn begins() {
    asks("again", "KeyR, PadBack");
    asks("back", "KeyQ, PadNorth");

    let is_recorded = recorded("best") != ();

    if is_recorded { best = recorded("best"); } else { best = best_among_saves(); }
    if !is_recorded && best > 0.0 { record("best", best); }
    if is_recorded { forget_best_among_saves(); }

    me.stands_ready();
}

fn best_among_saves() {
    let best = 0.0;

    for save in saves() {
        if save.name.starts_with("best-") {
            let seconds = parse_int(save.name.sub_string(5)) / 100.0;

            if best == 0.0 || seconds < best { best = seconds; }
        }
    }

    best
}

fn forget_best_among_saves() {
    for save in saves() {
        if save.name.starts_with("best-") { remove_save(save.name); }
    }
}

fn comes_back() {
    me.stands_ready();
}

fn told_as(seconds) {
    let whole = seconds.to_int();
    let minutes = whole / 60;
    let left = whole % 60;
    let hundredths = ((seconds - whole) * 100.0).to_int();
    let two = |number| if number < 10 { `0${number}` } else { `${number}` };

    `${minutes}:${two.call(left)}.${two.call(hundredths)}`
}

fn stands_ready() {
    this.puts_at(0);
    this.lights(0);
    this.hints_at(0);

    let done = find("panels/done");

    done.panel.shown = false;
}

fn puts_at(number) {
    let disc = find(`check-${number}-disc`);
    let check = find(`check-${number}`);
    let runner = find("runner/body");
    let eyes = find("runner/eyes");

    runner.place.at = stands_at(disc) + vec(0.0, 0.04, 0.0);
    eyes.place.bearing = check.place.bearing;
    eyes.place.pitch = -4.0;
}

fn lights(number) {
    for each in 0..7 {
        let disc = find(`check-${each}-disc`);

        disc.model.file = if each <= number { "models/drum-mint-1_6x0_04x1_6-lit.glb" } else { "models/drum-amber-1_6x0_04x1_6-lit.glb" };
    }
}

fn hints_at(number) {
    let hint = find("panels/hint");
    let title = find("panels/hint-title");
    let line = find("panels/hint-line");

    title.words.key = `move-${number}.title`;
    line.words.key = `move-${number}.how`;
    hint.fade(0.0, 0.0, "linear");
    hint.fade(1.0, 0.35, "out");
}

fn told(what, with_it) {
    if what == "off" && !is_timed && !is_home {
        is_timed = true;
        set_off = with_it;
        clock = 0.0;
        play("sounds/go.ogg", stands_at(find("runner/body")), -8.0);
    }

    if what == "reached" && with_it > reached && !is_home {
        reached = with_it;
        hints += 1;

        me.lights(reached);
        me.hints_at(reached);
        burst(find(`check-${reached}-sparks`), 60);
        play("sounds/chime.ogg", stands_at(find("runner/body")), -8.0);
        after(9.0, `hint-${hints}`);
    }

    if what == `hint-${hints}` {
        let hint = find("panels/hint");

        hint.fade(0.0, 0.8, "in");
    }

    if what == "home" && is_timed {
        clock = with_it - set_off;

        let is_best = best == 0.0 || clock < best;
        let title = find("panels/done-title");
        let time = find("panels/done-time");
        let line = find("panels/done-line");
        let done = find("panels/done");
        let hint = find("panels/hint");

        is_timed = false;
        is_home = true;

        if is_best {
            best = clock;
            record("best", best);
        }

        title.words.key = if is_best { "done.best" } else { "done.title" };
        time.words.says = told_as(clock);
        line.words.key = "done.line";
        line.words.given = given(#{ best: told_as(best), falls: falls });
        done.panel.shown = true;
        done.fade(0.0, 0.0, "linear");
        done.fade(1.0, 0.4, "out");
        hint.fade(0.0, 0.3, "in");
        burst(find("confetti"), 260);
        play("sounds/fanfare.ogg", stands_at(find("runner/body")), -6.0);
        rumble(0.4, 0.4, 0.3);
    }
}

fn each_step(seconds) {
    let runner = find("runner/body");

    if is_timed { clock += seconds; }

    if stands_at(runner).y < sea {
        let splash = find("splash");
        let at = stands_at(runner);

        splash.place.at = vec(at.x, sea - 0.5, at.z);
        burst(splash, 160);
        play("sounds/splash.ogg", vec(at.x, sea, at.z), 2.0);
        falls += 1;
        me.puts_at(if is_home { 0 } else { reached });
        set_velocity(runner, vec(0.0, 0.0, 0.0));
    }

    if pressed("back") && !is_home {
        me.puts_at(reached);
        set_velocity(runner, vec(0.0, 0.0, 0.0));
    }

    if pressed("again") {
        clock = 0.0;
        is_timed = false;
        is_home = false;
        reached = 0;
        falls = 0;
        me.stands_ready();
        set_velocity(runner, vec(0.0, 0.0, 0.0));
    }
}

fn each_frame(seconds) {
    let clock_said = find("panels/clock");
    let best_said = find("panels/best");

    clock_said.words.says = told_as(clock);
    best_said.words.given = given(#{ best: if best > 0.0 { told_as(best) } else { "–:––.––" } });
}
