let glows = 1.0;
let left = 0;

fn begins() {
    after(random(3.0, 6.0), "fails");
}

fn told(what, with_it) {
    if what == "fails" {
        left = 3 + (random() * 9.0).to_int();
        after(0.05, "blinks");
    }

    if what == "blinks" {
        left -= 1;
        glows = if left <= 0 { 1.0 } else if glows > 0.5 { random(0.02, 0.15) } else { random(0.7, 1.1) };
        me.model.nits = glows;

        if left > 0 {
            after(random(0.03, 0.22), "blinks");
        } else {
            after(random(4.0, 14.0), "fails");
        }
    }
}
