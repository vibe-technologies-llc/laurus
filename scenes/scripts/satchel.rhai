let sways_to = 0.35;
let seconds_to_and_fro = 3.4;

fn says(text) {
    let told = find("told");

    told.words.says = text;
}

fn tint_of(colour) {
    let tints = #{
        candle: vec(1.0, 0.72, 0.42),
        ember: vec(1.0, 0.2, 0.06),
        amber: vec(1.0, 0.45, 0.08),
        gold: vec(1.0, 0.65, 0.15),
        straw: vec(1.0, 0.9, 0.5),
        lime: vec(0.65, 1.0, 0.2),
        leaf: vec(0.15, 1.0, 0.25),
        sea: vec(0.1, 0.9, 0.75),
        ice: vec(0.6, 0.95, 1.0),
        sky: vec(0.25, 0.55, 1.0),
        violet: vec(0.55, 0.25, 1.0),
        rose: vec(1.0, 0.35, 0.6),
        moon: vec(0.8, 0.88, 1.0)
    };

    tints[colour]
}

fn lumens_of(strength) {
    let strengths = #{ dim: 250.0, plain: 900.0, bright: 2600.0 };

    strengths[strength]
}

fn gives_light() {
    let light = find("light");
    let colour = find("colour").choice.chosen;
    let strength = find("strength").choice.chosen;
    let belt = find("for-light");
    let holds = belt.children;

    light.lamp.tint = tint_of(colour);
    light.lamp.lumens = if holds.len() > 0 { lumens_of(strength) } else { 0.0 };
}

fn begins() {
    gives_light();
}

fn each_frame(seconds) {
    let light = find("light");
    let turned = seconds_since_the_start() * 360.0 / seconds_to_and_fro;
    let sways = if find("sways").tick.is_ticked { sways_to } else { 0.0 };

    light.place.at = vec(sin(turned.to_radians()) * sways, 2.3, 0.6);
}

fn told(what, with_it) {
    if what == "colour" || what == "strength" { gives_light(); }
}

fn would_take(thing, place) {
    let holds = place.children;

    return holds.len() == 0;
}

fn picks_up(thing) {
    says(`${thing.name}: where to?`);
}

fn sets_down(thing, place) {
    if place == () {
        says(`${thing.name} stays where it was.`);
        return;
    }

    thing.parent = place;
    says(`${thing.name}: ${place.name}.`);
    gives_light();
}

fn puts_back(thing) {
    says(`${thing.name} stays where it was.`);
}
