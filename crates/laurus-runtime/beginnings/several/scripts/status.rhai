fn how_it_stands() {
    if hosts() {
        let address = address_to_join_by();

        if address == () {
            return "You host";
        }

        return `You host. Others join at ${address}`;
    }

    if joined() {
        return "You are in another's game";
    }

    let ended = network_ended();

    if ended != () {
        return `It came to nothing: ${ended}`;
    }

    "{menu} to host or join"
}

fn each_frame(seconds) {
    let goal = "Stand on both plates to light the beacon";

    if find("light").lamp.lumens > 0.0 {
        goal = "The beacon is lit";
    }

    let says = `${goal}. ${how_it_stands()}`;

    if me.words.says != says {
        me.words.says = says;
    }
}
