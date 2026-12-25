fn each_frame(seconds) {
    let says = if joined() {
        "You joined. A plate holds the gate: stand on one for the other, or go through."
    } else if hosts() {
        "You host. Stand on a plate to hold the gate, then go through from the far one."
    } else {
        "A plate holds the gate. Push the crate onto it, or let someone who joins stand there."
    };

    if me.words.says != says {
        me.words.says = says;
    }
}
