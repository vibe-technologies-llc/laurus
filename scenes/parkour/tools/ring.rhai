fn tool() {
    #{
        name: "Copies in a ring",
        says: "Copies what is chosen and stands the copies in a ring around it.",
        takes: [
            #{ name: "what", kind: "chosen", says: "What stands in the middle" },
            #{ name: "copies", kind: "whole", says: "How many stand around each", first: 8, least: 1, most: 100 },
            #{ name: "radius", kind: "number", says: "Metres from the middle", first: 4.0, least: 0.1, most: 1000.0 },
            #{ name: "faces_in", kind: "flag", says: "Whether each is turned to the middle", first: true },
        ],
    }
}

fn runs(given) {
    if given.what.is_empty() {
        throw "choose what is to be copied";
    }

    let made = [];

    for id in given.what {
        let middle = read_part(id, "place").at;

        for nth in 0..given.copies {
            let bearing = 360.0 * nth / given.copies;
            let away = bearing.to_radians();
            let at = middle + vec(-away.sin(), 0, away.cos()) * given.radius;
            let copy = duplicate(id)[0];

            set_parts(copy, #{ place: #{ at: at } });

            if given.faces_in {
                set_parts(copy, #{ place: #{ bearing: bearing } });
            }

            made.push(copy);
        }
    }

    pick(made);
}
