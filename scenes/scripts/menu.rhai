let by = 0.1;

fn shows_how_loud() {
    for group in ["music", "effects", "ambience"] {
        let bar = find(group + "-loud");

        bar.panel.share = volume(group);
    }
}

fn begins() {
    asks("menu", "Escape, KeyP, PadStart");
    shows_how_loud();
}

fn each_frame(seconds) {
    if pressed("menu") {
        me.panel.shown = !me.panel.shown;
        shows_how_loud();
    }
}

fn told(what, with_it) {
    if what == "go on" {
        me.panel.shown = false;
        return;
    }

    let group = with_it.parent.name;
    let louder = if what == "louder" { by } else { -by };

    set_volume(group, max(0.0, min(1.0, volume(group) + louder)));
    shows_how_loud();
}
