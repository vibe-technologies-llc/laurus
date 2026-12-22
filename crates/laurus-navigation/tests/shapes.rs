use glam::DVec3;
use laurus_navigation::{Mesh, Shape, Stride, Tile, TileAt};

pub fn block(corners: [DVec3; 8]) -> Shape {
    let [a, b, c, d, e, f, g, h] = corners;
    let quad = |one, two, three, four| [[one, two, three], [one, three, four]];

    let triangles = [
        quad(e, h, g, f),
        quad(a, b, c, d),
        quad(a, e, f, b),
        quad(b, f, g, c),
        quad(c, g, h, d),
        quad(d, h, e, a),
    ]
    .into_iter()
    .flatten()
    .collect();

    Shape {
        triangles,
        is_filled: true,
        ..Shape::default()
    }
}

pub fn boxed(least: [f64; 3], most: [f64; 3]) -> Shape {
    let [least, most] = [least, most].map(DVec3::from);
    let at = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);

    block([
        at(least.x, least.y, least.z),
        at(most.x, least.y, least.z),
        at(most.x, least.y, most.z),
        at(least.x, least.y, most.z),
        at(least.x, most.y, least.z),
        at(most.x, most.y, least.z),
        at(most.x, most.y, most.z),
        at(least.x, most.y, most.z),
    ])
}

pub fn rising_east(least: [f64; 3], most: [f64; 3]) -> Shape {
    let [least, most] = [least, most].map(DVec3::from);
    let at = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
    let low = least.y + 0.01;

    block([
        at(least.x, least.y, least.z),
        at(most.x, least.y, least.z),
        at(most.x, least.y, most.z),
        at(least.x, least.y, most.z),
        at(least.x, low, least.z),
        at(most.x, most.y, least.z),
        at(most.x, most.y, most.z),
        at(least.x, low, most.z),
    ])
}

pub fn stair(from: [f64; 3], steps: usize, rise: f64, tread: f64, wide: f64) -> Vec<Shape> {
    let [x, y, z] = from;

    (0..steps)
        .map(|step| {
            let near = z + tread * step as f64;

            boxed(
                [x, y - 0.5, near],
                [x + wide, y + rise * (step + 1) as f64, near + tread],
            )
        })
        .collect()
}

pub fn floor(across: f64) -> Shape {
    boxed([-1.0, -1.0, -1.0], [across + 1.0, 0.0, across + 1.0])
}

pub fn laid(stride: Stride, shapes: &[Shape], tiles: &[TileAt]) -> Mesh {
    let mut mesh = Mesh::new(stride);

    for at in tiles {
        mesh.lay(Tile::built(*at, &stride, shapes).expect("a tile"));
    }

    mesh
}

pub fn tiles(across: i32) -> Vec<TileAt> {
    (0..across)
        .flat_map(|x| (0..across).map(move |z| TileAt { x, z }))
        .collect()
}
