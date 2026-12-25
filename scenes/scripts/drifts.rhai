let metres = 0.6;
let seconds_there_and_back = 6.0;
let gone = 0.0;
let from = ();

fn each_step(seconds) {
    if from == () {
        from = me.place.at.x;
    }

    gone += seconds;
    me.place.at.x = from + metres * sin(gone * 6.2832 / seconds_there_and_back);
}
