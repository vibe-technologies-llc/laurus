fn tool() {
    #{
        name: "Random turn",
        says: "Turns each of what is chosen by chance, and makes it a little larger or smaller.",
        takes: [
            #{ name: "what", kind: "chosen", says: "What is turned" },
            #{ name: "turn", kind: "number", says: "Degrees it is turned to either side at most", first: 180.0, least: 0, most: 180 },
            #{ name: "grows", kind: "number", says: "The share of its size it grows or shrinks by at most", first: 0.1, least: 0, most: 0.9 },
            #{ name: "seed", kind: "whole", says: "Another number is another throw of the dice", first: 1, least: 1, most: 1000000 },
        ],
    }
}

fn runs(given) {
    if given.what.is_empty() {
        throw "choose what is to be turned";
    }

    seed(given.seed);

    for id in given.what {
        let place = read_part(id, "place");

        if place == () {
            warns(`${id} has no place and was left as it is`);

            continue;
        }

        let bearing = (place.bearing + random(-given.turn, given.turn)) % 360.0;
        let scale = place.scale * (1.0 + random(-given.grows, given.grows));

        set_parts(id, #{ place: #{ bearing: bearing, scale: scale } });
    }
}
