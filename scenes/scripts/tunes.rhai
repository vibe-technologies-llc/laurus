let bass = 0.0;
let plucks = 0.0;
let bells = 0.0;
let storms = false;
let struck = 0.0;

fn each_frame(seconds) {
    let at = stands_at(find("someone"));

    bass = nearness(at, "bass");
    plucks = nearness(at, "plucks");
    bells = nearness(at, "bells");
    struck *= exp(-seconds * 6.0);

    let lumens = 900.0 + 900.0 * struck;

    shines("bass-lamp", bass * lumens);
    shines("plucks-lamp", plucks * lumens);
    shines("bells-lamp", bells * lumens);

    let is_in_it = (at - stands_at(find("storm-post"))).length() < 6.0;

    if is_in_it != storms {
        storms = is_in_it;

        if storms {
            go_over(find("storm"), "bar", 0.0);
        } else {
            go_over(find("calm"), "bar", 2.4);
        }
    }
}

fn beats(music, bar, beat) {
    struck = if beat == 1 { 1.0 } else { 0.4 };
}

fn nearness(at, post) {
    let away = (at - stands_at(find(post))).length();

    min(max((5.0 - away) / 3.0, 0.0), 1.0)
}

fn shines(lamp, lumens) {
    let lamp = find(lamp);

    lamp.lamp.lumens = 40.0 + lumens;
}
