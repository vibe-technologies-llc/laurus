use std::collections::BTreeSet;

use super::{Lie, Tile};

const SPELT: [&str; 8] = ["12", "12r", "12rr", "12l", "12m", "12mr", "12mrr", "12ml"];

#[test]
fn a_tile_says_each_of_the_eight_ways_it_lies_and_reads_back_as_it_said_it() {
    for (lie, spelt) in Lie::ALL.into_iter().zip(SPELT) {
        let tile = Tile::new(12, lie).expect("a tile");

        assert_eq!(tile.to_string(), spelt);
        assert_eq!(Tile::read(spelt), Some(tile));
        assert_eq!(
            [tile.number(), u32::from(tile.lie().way())],
            [12, u32::from(lie.way())]
        );
    }
}

#[test]
fn letters_in_another_order_are_read_as_done_one_after_another() {
    for (word, spelt) in [
        ("3rm", "3ml"),
        ("3ll", "3rr"),
        ("3lm", "3mr"),
        ("3rmr", "3m"),
        ("3rrm", "3mrr"),
    ] {
        assert_eq!(Tile::read(word).expect(word).to_string(), spelt, "{word}");
    }
}

#[test]
fn what_is_no_tile_is_refused() {
    let past = (Tile::MOST_NUMBER + 1).to_string();

    for word in [
        "",
        "r",
        "12rl",
        "12rrr",
        "12mm",
        "12x",
        "12r5",
        "-3r",
        past.as_str(),
    ] {
        assert_eq!(Tile::read(word), None, "{word}");
    }

    assert_eq!(
        Tile::read(&Tile::MOST_NUMBER.to_string()).map(Tile::number),
        Some(Tile::MOST_NUMBER)
    );
    assert_eq!(size_of::<Option<Tile>>(), 4);
}

#[test]
fn the_eight_ways_are_eight_ways_to_lay_a_square_on_itself_and_each_is_undone() {
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let laid: BTreeSet<String> = Lie::ALL
        .into_iter()
        .map(|lie| format!("{:?}", corners.map(|corner| lie.moves(corner))))
        .collect();

    assert_eq!(laid.len(), 8);

    for lie in Lie::ALL {
        for corner in corners {
            assert_eq!(lie.moves_back(lie.moves(corner)), corner);
        }

        assert_eq!(lie.turned_right().turned_left(), lie);
        assert_eq!(lie.mirrored().mirrored(), lie);

        for corner in corners {
            let [across, up] = lie.moves(corner);

            assert_eq!(lie.turned_right().moves(corner), [up, 1.0 - across]);
            assert_eq!(lie.mirrored().moves(corner), [1.0 - across, up]);
        }
    }
}

#[test]
fn a_quarter_turn_right_carries_the_top_to_the_right() {
    let turned = Lie::AS_IT_IS.turned_right();

    assert_eq!(turned.moves([0.5, 1.0]), [1.0, 0.5]);
    assert_eq!(turned.leads([0.0, 1.0]), [1.0, 0.0]);
    assert_eq!(turned.leads([1.0, 0.0]), [0.0, -1.0]);
}
