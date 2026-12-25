let opens_the_menu = "scripted/menu";

fn says(of, text) {
    let button = find(of);

    button.words.says = text;
}

fn shows_the_settings() {
    for one in [["subtitles", "chosen-subtitles"], ["larger_words", "chosen-words"], ["less_motion", "chosen-motion"]] {
        let now = setting(one[0]);

        says(one[1], `${now.title}: ${now.shown}`);
    }
}

fn shows_the_keys(menu) {
    for one in actions() {
        if one.id == menu {
            says("chosen-menu-key", `Open the menu: ${one.keyboard}, ${one.pad}`);
        }
    }
}

fn chooses_the_next(id) {
    let one = setting(id);
    let after = 0;

    for at in 0..one.choices.len() {
        if one.choices[at] == one.value { after = (at + 1) % one.choices.len(); }
    }

    set_setting(id, one.choices[after]);
}

fn told(what, with_it) {
    switch what {
        "open" => { me.panel.shown = true; shows_the_settings(); shows_the_keys(opens_the_menu); }
        "subtitles" | "less_motion" => { set_setting(what, !setting(what).value); shows_the_settings(); }
        "larger_words" => { chooses_the_next(what); shows_the_settings(); }
        "rebind" => { bind(opens_the_menu); says("chosen-menu-key", "Press a key or a button"); }
        "bound" | "binding given up" => { shows_the_keys(opens_the_menu); }
        "binding clashes" => { settle_clash("take"); }
        "restore" => { restore_actions(); shows_the_keys(opens_the_menu); }
        "back" => { give_up_binding(); me.panel.shown = false; tell(find("panel"), "back"); }
    }
}
