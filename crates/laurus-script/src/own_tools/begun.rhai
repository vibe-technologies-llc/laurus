fn tool() {
    #{
        name: "Ring",
        says: "Sets out in a ring what is chosen, around where it stands on the average.",
        takes: [
            #{ name: "what", kind: "chosen", says: "What is to stand in the ring" },
            #{ name: "radius", kind: "number", says: "Metres from the middle", first: 4.0, least: 0.1, most: 1000.0 },
            #{ name: "faces_in", kind: "flag", says: "Whether each is turned to the middle", first: true },
        ],
    }
}

fn runs(given) {
    let all = given.what;

    if all.is_empty() {
        throw "choose what is to stand in the ring";
    }

    let middle = vec(0, 0, 0);

    for id in all {
        middle += read_part(id, "place").at / all.len();
    }

    for (id, nth) in all {
        let bearing = 360.0 * nth / all.len();
        let away = bearing.to_radians();
        let at = middle + vec(-away.sin(), 0, away.cos()) * given.radius;

        set_parts(id, #{ place: #{ at: at } });

        if given.faces_in {
            set_parts(id, #{ place: #{ bearing: bearing } });
        }
    }

    print(`${all.len()} stand in the ring`);
}
