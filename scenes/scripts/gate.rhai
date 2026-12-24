let coins = 1;

fn begins() {
    asks("again", "KeyR");
}

fn each_frame(seconds) {
    if pressed("again") && !story_plays(me) {
        play_story(me);
    }
}

fn told(what, with_it) {
    print(`the ${what} is open`);
}

fn ends(what) {
    if what.id == me.id {
        print("R talks to the watchman again");
    }
}
