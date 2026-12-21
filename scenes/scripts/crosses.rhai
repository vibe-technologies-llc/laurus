let here = ();
let there = ();

fn begins() {
    here = stands_at(me);
    there = vec(-here.x, here.y, here.z);
    go_to(me, there);
}

fn told(what, with_it) {
    if what != "arrived" {
        return;
    }

    let back = here;

    here = there;
    there = back;
    go_to(me, there);
}
