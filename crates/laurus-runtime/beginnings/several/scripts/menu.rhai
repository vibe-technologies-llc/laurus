fn begins() {
    asks("menu", "Escape, KeyM, PadStart");
}

fn each_frame(seconds) {
    if pressed("menu") {
        me.panel.shown = !me.panel.shown;
    }
}

fn told(what, with_it) {
    switch what {
        "host" => host(),
        "join" => join(find("address").words.says),
        "alone" => go_on_alone(),
        _ => return,
    }

    me.panel.shown = false;
}
