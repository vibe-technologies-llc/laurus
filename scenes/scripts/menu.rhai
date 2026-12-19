let by = 0.1;
let saved_as = "menu";

fn shows_how_loud() {
    for group in ["music", "effects", "ambience"] {
        let bar = find(group + "-loud");

        bar.panel.share = volume(group);
    }
}

fn says(of, text) {
    let button = find(of);

    button.words.says = text;
}

fn says_what_can_be_done() {
    says("save", "Save");
    says("load", "Go back to what was saved");
}

fn closes() {
    this.panel.shown = false;
    go_on();
}

fn begins() {
    asks("menu", "Escape, KeyP, PadStart");
    shows_how_loud();
}

fn comes_back() {
    me.closes();
}

fn each_frame(seconds) {
    if pressed("menu") {
        if me.panel.shown {
            me.closes();
        } else {
            me.panel.shown = true;
            shows_how_loud();
            says_what_can_be_done();
            pause();
        }
    }
}

fn told(what, with_it) {
    switch what {
        "go on" => { me.closes(); return; }
        "save" => { save(saved_as); return; }
        "saved" => { says("save", "Saved"); return; }
        "not saved" => { says("save", "It could not be saved"); return; }
        "load" => { load(saved_as); return; }
        "not loaded" => { says("load", "There is nothing to go back to"); return; }
        "start over" => { start_over(); return; }
        "leave" => { leave(); return; }
    }

    let group = with_it.parent.name;
    let louder = if what == "louder" { by } else { -by };

    set_volume(group, max(0.0, min(1.0, volume(group) + louder)));
    shows_how_loud();
}
