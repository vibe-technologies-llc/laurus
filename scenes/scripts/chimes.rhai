let waits = 4.0;
let silent_for = 0.0;

fn each_frame(seconds) {
    if me.sound.plays {
        silent_for = 0.0;
    } else {
        silent_for += seconds;
    }

    if silent_for >= waits {
        silent_for = 0.0;
        me.sound.plays = true;
    }
}
