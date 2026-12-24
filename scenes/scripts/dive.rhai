let above = 1.4;
let below = -1.7;
let dives_in = 2.5;
let seconds_of_each = 7.0;
let turns = [
    ["In the air", ""],
    ["Under water", ""],
    ["In the air", ""],
    ["The voice over the telephone", "over-the-telephone"],
    ["The voice over a bad radio", "over-a-bad-radio"],
    ["The voice through a door", "through-a-door"],
    ["Ears that ring", "ears-that-ring"],
];
let gone = 0.0;
let turn = -1;

fn each_frame(seconds) {
    gone += seconds;

    let next = (gone / seconds_of_each).to_int() % turns.len();

    if next != turn {
        turn = next;
        begins_turn(turns[turn]);
    }

    let wanted = if turn == 1 { below } else { above };
    let nearer = seconds * (above - below) / dives_in;
    let height = me.place.at.y;

    me.place.at.y = if height < wanted { min(height + nearer, wanted) } else { max(height - nearer, wanted) };
}

fn begins_turn(now) {
    let said = find("said");

    said.words.says = now[0];

    for treated in ["over-the-telephone", "over-a-bad-radio", "through-a-door", "ears-that-ring"] {
        let line = find(treated);

        line.treats.share = if treated == now[1] { 1.0 } else { 0.0 };
    }
}
