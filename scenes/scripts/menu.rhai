let by = 0.1;

fn shows_how_loud() {
    for group in ["music", "effects", "ambience"] {
        let bar = find(group + "-loud");

        bar.panel.share = volume(group);
    }
}

fn closes() {
    this.panel.shown = false;
    go_on();
}

fn begins() {
    asks("menu", "Escape, KeyP, PadStart");
    shows_how_loud();
}

fn each_frame(seconds) {
    if pressed("menu") {
        if me.panel.shown {
            me.closes();
        } else {
            me.panel.shown = true;
            shows_how_loud();
            pause();
        }
    }
}

fn told(what, with_it) {
    switch what {
        "go on" => { me.closes(); return; }
        "start over" => { start_over(); return; }
        "leave" => { leave(); return; }
    }

    let group = with_it.parent.name;
    let louder = if what == "louder" { by } else { -by };

    set_volume(group, max(0.0, min(1.0, volume(group) + louder)));
    shows_how_loud();
}
