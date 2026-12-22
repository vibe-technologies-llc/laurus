let was = "on foot";
let fell_at = 0.0;

fn sounds(file, decibels, spread) {
    let heard = play(`sounds/${file}.ogg`, stands_at(this) + vec(0.0, 0.3, 0.0), decibels);

    heard.sound.pitch = random(1.0 - spread, 1.0 + spread);
}

fn told(what, with_it) {
    if what == "step" {
        let speed = velocity(me).flat().length();

        me.sounds("step", -20.0 + min(speed, 9.0) * 1.1, 0.08);
    }
}

fn each_step(seconds) {
    let does = doing(me);
    let goes = velocity(me);

    if does != was {
        if does == "in the air" && goes.y > 2.0 {
            me.sounds("leap", -12.0, 0.06);
        }

        if does == "on foot" && was == "in the air" {
            let hard = min(max(-fell_at, 0.0) / 14.0, 1.0);

            if hard > 0.2 {
                me.sounds("land", -18.0 + 12.0 * hard, 0.05);
                burst(find("dust"), (30.0 * hard).to_int());
            }

            if hard > 0.7 { rumble(0.5 * hard, 0.2, 0.14); }
        }

        if does == "sliding" { me.sounds("slide", -10.0, 0.05); }
        if does == "running on a wall" { me.sounds("grab", -14.0, 0.08); }
        if does == "vaulting" { me.sounds("vault", -9.0, 0.06); }

        if does == "hanging" {
            me.sounds("grab", -8.0, 0.05);
            rumble(0.2, 0.3, 0.08);
        }
    }

    if does == "sliding" { burst(find("dust"), 1); }

    was = does;
    fell_at = goes.y;
}

fn each_frame(seconds) {
    let speed = velocity(me).length();
    let share = min(max(speed - 5.0, 0.0) / 9.0, 1.0);
    let eased = 1.0 - 0.04 ** (seconds * 2.0);
    let air = find("air");

    air.sound.decibels += (-44.0 + 26.0 * share - air.sound.decibels) * eased;
}
