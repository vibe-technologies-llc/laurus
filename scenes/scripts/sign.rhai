fn each_frame(seconds) {
    let says = `Through: ${find("tally").name} of 2`;

    if me.words.says != says {
        me.words.says = says;
    }
}
