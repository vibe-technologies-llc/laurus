let places = [vec(3.50, -6.00, 0.0), vec(-3.50, -6.00, 0.0), vec(-3.00, -3.25, 0.0), vec(2.50, -3.00, 0.0)];
let next = 0;

fn told(what, with_it) {
    if what == "arrived" {
        next = (next + 1) % places.len();
        go_to(me, places[next]);
    }
}
