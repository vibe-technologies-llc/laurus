use glam::{DVec3, Mat3};
use laurus_navigation::Seen;
use laurus_scene::{Lattice, Standing, Tilemap, Tiles, Weave};

use super::Paved;

#[test]
fn tiles_of_a_kind_are_ground_of_it_from_above_whatever_their_grid() {
    let row = |row: usize| -> String {
        (0..32)
            .map(|column| {
                if column % 9 == 4 || row % 7 == 3 {
                    "1 "
                } else {
                    "0 "
                }
            })
            .collect()
    };
    let tiles = Tiles::read(&(0..32).map(row).collect::<Vec<_>>().join("\n")).expect("a map");

    for grid in Weave::ALL {
        let tilemap = Tilemap {
            grid: grid.name().to_owned(),
            tiles: tiles.clone().into(),
            kinds: "grass 0\npath 1".to_owned(),
            metres: 1.5,
            ..Tilemap::default()
        };
        let lattice = Lattice::of(&tilemap);
        let stands = Standing {
            at: DVec3::new(-3.0, 2.0, 0.0),
            turned: Mat3::from_rotation_z(0.3),
        };

        let paved = Paved::now(None, &tilemap, &stands, false);

        for row in 0..32_i64 {
            for column in 0..32_i64 {
                let away = (lattice.middle([column, row]) * 1.5).extend(0.0);
                let place = stands.at + stands.turned.as_dmat3() * away;
                let kind = tiles.number_at(column as usize, row as usize);
                let around = DVec3::splat(0.2);

                let [on_the_floor, beside] =
                    [place - around, place + around].map(|at| DVec3::new(at.x, 0.0, -at.y));

                assert_eq!(
                    paved.kind_at(Seen::FromAbove, place),
                    kind.map(|kind| kind as usize),
                    "{grid:?}"
                );
                assert!(paved.is_met_by(
                    Seen::FromAbove,
                    on_the_floor.min(beside),
                    on_the_floor.max(beside)
                ));
            }
        }
    }
}
