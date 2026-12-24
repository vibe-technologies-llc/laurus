use std::{
    collections::BTreeMap,
    f32::consts::FRAC_PI_2,
    fs,
    path::{Path, PathBuf},
};

use glam::{Affine3A, Vec2, Vec3};
use laurus_asset::{
    Cut, Error, Library, Material, Misspelt, Model, Surface, imported, links_of, name_of_a_model,
};

use crate::Scratch;

pub const BROUGHT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/brought");

const OF_THE_THINGS: [&str; 4] = ["things.mtl", "checks.png", "rough.png", "bumps.png"];

#[derive(Clone, Copy, Debug)]
pub struct Stood {
    pub place: Vec3,
    pub normal: Vec3,
    pub at: Vec2,
}

pub struct Bench {
    pub scratch: Scratch,
    pub library: Library,
}

impl Bench {
    pub fn set_up() -> Self {
        let scratch = Scratch::made();

        Self {
            library: Library::in_folder(scratch.path("library")),
            scratch,
        }
    }

    pub fn brings(&self, files: &[&str]) -> PathBuf {
        for file in files {
            let bytes = fs::read(Path::new(BROUGHT).join(file)).expect("a file brought in");

            self.scratch.write(file, &bytes);
        }

        self.scratch.path(files[0])
    }

    pub fn model(&self, file: &Path) -> Model {
        imported(file, &self.library).expect("a model").it
    }

    pub fn made(&self, files: &[(&str, &str)]) -> Result<Model, Error> {
        for (file, text) in files {
            self.scratch.write(file, text.as_bytes());
        }

        imported(&self.scratch.path(files[0].0), &self.library).map(|cooked| cooked.it)
    }
}

pub fn affine(rows: &[[f32; 4]; 3]) -> Affine3A {
    let [x, y, z] = rows;

    let column = |at: usize| Vec3::new(x[at], y[at], z[at]);

    Affine3A::from_cols(
        column(0).into(),
        column(1).into(),
        column(2).into(),
        column(3).into(),
    )
}

pub fn slot_of(model: &Model, material: u32) -> String {
    model.slot(material as usize).replace(' ', "_")
}

pub fn stood(model: &Model) -> BTreeMap<String, Vec<[Stood; 3]>> {
    let mut stood: BTreeMap<String, Vec<[Stood; 3]>> = BTreeMap::new();

    for placing in &model.placings {
        let mesh = &model.meshes[placing.mesh as usize];
        let stands = affine(&placing.rows);
        let turns = stands.matrix3.inverse().transpose();

        let corner = |index: u32| {
            let from = index as usize * laurus_core::BYTES_OF_A_CORNER;
            let corner = mesh
                .grid
                .unpacked(mesh.corners[from..].first_chunk().expect("a corner"));

            Stood {
                place: stands.transform_point3(corner.position.into()),
                normal: (turns * Vec3::from(corner.normal)).normalize(),
                at: corner.at.into(),
            }
        };

        stood
            .entry(slot_of(model, mesh.material))
            .or_default()
            .extend(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|triangle| triangle.map(corner)),
            );
    }

    stood
}

fn area(triangles: &[[Stood; 3]]) -> f32 {
    triangles
        .iter()
        .map(|[a, b, c]| (b.place - a.place).cross(c.place - a.place).length() * 0.5)
        .sum()
}

pub fn stand_alike(one: &Model, other: &Model, within: f32, turned: f32) {
    let [one, other] = [one, other].map(stood);

    assert_eq!(
        one.keys().collect::<Vec<_>>(),
        other.keys().collect::<Vec<_>>()
    );

    for (material, ours) in &one {
        let theirs = &other[material];

        assert!(
            (area(ours) - area(theirs)).abs() < within * 10.0,
            "{material}: {} and {}",
            area(ours),
            area(theirs)
        );

        for (some, others) in [(ours, theirs), (theirs, ours)] {
            for corner in some.iter().flatten() {
                let has_one_like_it = others.iter().flatten().any(|other| {
                    corner.place.distance(other.place) < within
                        && corner.normal.distance(other.normal) < turned
                        && corner.at.distance(other.at) < within
                });

                assert!(has_one_like_it, "{material}: {corner:?}");
            }
        }
    }
}

pub fn material<'a>(model: &'a Model, name: &str) -> &'a Material {
    (0..model.materials.len())
        .find(|at| slot_of(model, *at as u32) == name)
        .map(|at| &model.materials[at])
        .expect("a material of that name")
}

pub fn finish(material: &Material) -> [f32; 2] {
    match material.surface {
        Surface::MetalAndRoughness {
            metalness,
            roughness,
            ..
        } => [metalness, roughness],

        Surface::SpecularAndGloss { .. } => panic!("{material:?}"),
    }
}

pub fn is_near(one: &[f32], other: &[f32]) -> bool {
    one.iter()
        .zip(other)
        .all(|(one, other)| (one - other).abs() < 2e-3)
}

pub fn wear_alike(one: &Model, other: &Model, names: &[&str]) {
    for name in names {
        let [ours, theirs] = [one, other].map(|model| material(model, name));

        assert!(
            is_near(&ours.colour.factor, &theirs.colour.factor),
            "{name}: {:?} and {:?}",
            ours.colour,
            theirs.colour
        );
        assert!(
            is_near(&finish(ours), &finish(theirs)),
            "{name}: {:?} and {:?}",
            ours.surface,
            theirs.surface
        );
        assert!(
            is_near(&ours.glow.factor, &theirs.glow.factor),
            "{name}: {:?} and {:?}",
            ours.glow,
            theirs.glow
        );
        assert!(
            is_near(&[ours.relief.factor], &[theirs.relief.factor]),
            "{name}"
        );
        assert!(
            is_near(
                &[ours.reflects.strength.factor],
                &[theirs.reflects.strength.factor]
            ),
            "{name}"
        );
        assert_eq!(ours.cut, theirs.cut, "{name}");

        for [mine, others] in [
            [ours.colour.texture, theirs.colour.texture],
            [ours.relief.texture, theirs.relief.texture],
        ] {
            let named = |model: &Model, texture: Option<u32>| {
                texture.map(|texture| model.textures[texture as usize])
            };

            assert_eq!(named(one, mine), named(other, others), "{name}");
        }
    }
}

const EACH_THING: [&str; 4] = ["Wood_planks", "Steel", "Lamp", "Pane"];

#[test]
fn an_obj_stands_and_is_worn_as_the_gltf_of_the_same_scene() {
    let bench = Bench::set_up();
    let files = [&["things.obj"], &OF_THE_THINGS[..]].concat();

    let obj = bench.model(&bench.brings(&files));
    let gltf = bench.model(&bench.brings(&["things.glb"]));

    assert_eq!(obj.placings.len(), gltf.placings.len());

    stand_alike(&obj, &gltf, 2e-3, 0.01);
    wear_alike(&obj, &gltf, &EACH_THING);

    assert!(is_near(&[material(&obj, "Pane").index], &[1.33]));
}

#[test]
fn an_obj_without_normals_is_smooth_by_its_groups_and_without_physical_words_nearly_as_it_was() {
    let bench = Bench::set_up();
    let files = [
        &["things-plain.obj", "things-plain.mtl"],
        &OF_THE_THINGS[1..],
    ]
    .concat();

    let obj = bench.model(&bench.brings(&files));
    let gltf = bench.model(&bench.brings(&["things.glb"]));

    stand_alike(&obj, &gltf, 2e-3, TURNED_BY_SQUASHING);
    wear_alike(&obj, &gltf, &["Lamp", "Pane"]);
}

#[test]
fn an_obj_links_to_its_materials_and_their_pictures_and_is_another_once_one_of_them_changes() {
    let bench = Bench::set_up();
    let files = [&["things.obj"], &OF_THE_THINGS[..]].concat();

    let path = bench.brings(&files);

    let mut links = links_of(&path).expect("its links");
    let mut wanted = OF_THE_THINGS.map(|file| bench.scratch.path(file)).to_vec();

    links.sort();
    wanted.sort();

    assert_eq!(links, wanted);

    let before = name_of_a_model(&path).expect("a name");

    fs::remove_file(bench.scratch.path("rough.png")).expect("a file");

    let without = name_of_a_model(&path).expect("a name");
    let model = bench.model(&path);

    assert_ne!(before, without);
    assert_eq!(model.textures.len(), 2);
    assert_eq!(links_of(&path).expect("its links").len(), 3);
}

const TURNED_BY_SQUASHING: f32 = 0.1;

const FACES: &str = "\u{feff}# by hand\r
v 0 0 0\r
v 1 0 0\r
v 1 1 0\r
vt 0.25 0.75\r
g one\r
f 1/1 2/1 \\\r
  3/1\r
g two extra words\r
v 0 0 5 1.0\r
v 1 0 5\r
v 0 1 5\r
f -3 -2 -1\r
g one\r
l 1 2 3\r
f 3//9 2//9 1//9\r
f 1 2\r
";

#[test]
fn an_obj_is_read_however_its_lines_end_and_its_corners_are_counted() {
    let bench = Bench::set_up();

    for text in [
        FACES.to_owned(),
        FACES.replace('\r', ""),
        FACES.replace("\r\n", "\r"),
    ] {
        let model = bench.made(&[("faces.obj", &text)]).expect("a model");
        let stood = stood(&model);
        let triangles: Vec<_> = stood.values().flatten().collect();

        assert_eq!(model.placings.len(), 2);
        assert_eq!(model.materials.len(), 2);
        assert_eq!(triangles.len(), 2);

        let [near, far] = [0.0, 5.0].map(|depth| {
            triangles
                .iter()
                .find(|[corner, ..]| (corner.place.z - depth).abs() < 1e-3)
                .expect("a triangle at that depth")
        });

        assert!(
            near.iter()
                .all(|corner| corner.at.distance(Vec2::splat(0.25)) < 1e-3)
        );
        assert!((far[0].normal - Vec3::Z).length() < 1e-3);
    }
}

#[test]
fn an_obj_that_is_misspelt_says_in_which_line_and_what_is_wrong() {
    let bench = Bench::set_up();
    let square = "v 0 0 0\nv 1 0 0\nv 1 1 0\n";

    for (text, wrong) in [
        ("v 0 0\n", (1, Misspelt::Numbers)),
        ("# a\n\nv 0 0 nought\n", (3, Misspelt::Numbers)),
        ("v 0 1e39 0\n", (1, Misspelt::NotFinite)),
        ("v 0 nan 0\n", (1, Misspelt::NotFinite)),
        (&format!("{square}f 1 2 4\n"), (4, Misspelt::NoSuchPlace(4))),
        (&format!("{square}f 1 2 0\n"), (4, Misspelt::NoSuchPlace(0))),
        (
            &format!("{square}f 1 2 -4\n"),
            (4, Misspelt::NoSuchPlace(-4)),
        ),
        (&format!("{square}f 1 2 x\n"), (4, Misspelt::Numbers)),
    ] {
        let read = bench.made(&[("wrong.obj", text)]);

        assert!(
            matches!(read, Err(Error::MisspeltObj { line, why }) if (line, why) == wrong),
            "{text}: {read:?}"
        );
    }

    for nothing in ["", "no model at all", square] {
        let read = bench.made(&[("wrong.obj", nothing)]);

        assert!(matches!(read, Err(Error::HoldsNoFace { .. })), "{read:?}");
    }
}

#[test]
fn a_scan_far_from_the_origin_keeps_its_shape_and_one_with_colours_wears_them() {
    let bench = Bench::set_up();
    let far = "v 500000.25 6000000.25 10 1 0.5 0\nv 500001.25 6000000.25 10 1 1 1\n\
               v 500000.25 6000001.5 10 0 0 0\nf 1 2 3\n";

    let model = bench.made(&[("far.obj", far)]).expect("a model");
    let placing = &model.placings[0];
    let stood = stood(&model);
    let [a, b, c] = stood.values().flatten().next().expect("a triangle");

    assert_eq!(
        placing.rows.map(|row| row[3]),
        [500_000.0, 6_000_000.0, 10.0]
    );
    assert!((b.place - a.place).length() - 1.0 < 0.07 && (c.place - a.place).y > 1.0);

    let mesh = &model.meshes[0];

    assert!((mesh.grid.half - 0.625).abs() < 0.01, "{:?}", mesh.grid);
    assert!(mesh.besides.what.is_tinted);

    let tints: Vec<[f32; 4]> = mesh
        .besides
        .bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(laurus_core::unpacked_tint)
        .collect();

    assert!(
        tints
            .iter()
            .any(|tint| is_near(tint, &[1.0, 0.214, 0.0, 1.0])),
        "{tints:?}"
    );
}

#[test]
fn what_an_mtl_says_the_old_way_is_a_material_as_near_as_it_can_be_said() {
    let bench = Bench::set_up();
    let faces = "mtllib old ways.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\n";
    let each: String = ["dull", "shiny", "leaf", "pane", "bumpy", "nowhere"]
        .iter()
        .map(|name| format!("usemtl {name}\nf 1/1 2/2 3/3\n"))
        .collect();
    let materials = "newmtl dull\nKd 0.2 0.4 0.6\nKs 1 1 1\nNs 900\nillum 1\n\
        newmtl shiny\nKd 1 1 1\nKs 0.25 0.125 0\nNs 100\nillum 2\nNi 1.3\nmap_Kd elsewhere.tga\n\
        newmtl leaf\nmap_Kd -clamp on -s 2 3 1 -o 0.5 0.25 checks.png\nmap_d holes.png\nKd 0 0 0\n\
        newmtl pane\nTr 0.75\n\
        newmtl bumpy\nbump -bm 0.3 heights.png\nmap_Pr rough.png\nPm 1\n";

    bench.brings(&["checks.png", "rough.png"]);
    bench.scratch.write(
        "holes.png",
        &crate::importing::drawn(|texel| [if texel % 8 < 4 { 0 } else { 255 }; 4]),
    );
    bench.scratch.write(
        "heights.png",
        &crate::importing::drawn(|texel| [(texel % 8 * 30) as u8, 0, 0, 255]),
    );

    let model = bench
        .made(&[
            ("old.obj", &(faces.to_owned() + &each)),
            ("old ways.mtl", materials),
        ])
        .expect("a model");
    let worn = |name: &str| material(&model, name);

    assert_eq!(finish(worn("dull")), [0.0, 1.0]);
    assert_eq!(worn("dull").reflects.strength.factor, 0.0);
    assert!(is_near(&worn("dull").colour.factor, &[0.2, 0.4, 0.6, 1.0]));

    assert!(is_near(&finish(worn("shiny")), &[0.0, 0.374]));
    assert!(is_near(
        &worn("shiny").reflects.colour.factor,
        &[1.0, 0.5, 0.0]
    ));
    assert_eq!(worn("shiny").reflects.strength.factor, 0.5);
    assert_eq!(worn("shiny").index, 1.3);
    assert_eq!(worn("shiny").colour.texture, None);

    assert_eq!(worn("leaf").cut, Cut::Below(0.5));
    assert!(is_near(&worn("leaf").colour.factor, &[1.0; 4]));

    assert_eq!(worn("pane").cut, Cut::ByChance);
    assert_eq!(worn("pane").colour.factor[3], 0.25);

    assert_eq!(finish(worn("bumpy")), [1.0, 1.0]);
    assert_eq!(worn("bumpy").relief.factor, 0.3);
    assert!(worn("bumpy").relief.texture.is_some());

    assert!(is_near(&finish(worn("nowhere")), &[0.0, 0.5]));

    let stood = stood(&model);
    let spots: Vec<Vec2> = stood["leaf"][0].iter().map(|corner| corner.at).collect();

    for spot in [[0.5, 0.75], [2.5, 0.75], [0.5, -2.25]] {
        assert!(
            spots.iter().any(|held| held.distance(spot.into()) < 1e-3),
            "{spot:?} among {spots:?}"
        );
    }
}

#[test]
fn a_coat_and_a_highlight_drawn_out_that_an_mtl_says_are_read() {
    let bench = Bench::set_up();
    let faces = "mtllib made.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\n";
    let each: String = ["paint", "worn", "plain", "steel", "mirror"]
        .iter()
        .map(|name| format!("usemtl {name}\nf 1/1 2/2 3/3\n"))
        .collect();
    let materials = "newmtl paint\nPr 0.6\nPc 0.8\nPcr 0.05\n\
        newmtl worn\nPr 0.6\nmap_Pc checks.png\nmap_Pcr rough.png\n\
        newmtl plain\nPr 0.4\nPc 0\nPcr 0.03\naniso 0\nanisor 0\n\
        newmtl steel\nPm 1\nPr 0.4\naniso 0.8\nanisor 0.25\n\
        newmtl mirror\nPm 1\nPr 0\naniso 0.8\n";

    bench.brings(&["checks.png", "rough.png"]);

    let model = bench
        .made(&[
            ("made.obj", &(faces.to_owned() + &each)),
            ("made.mtl", materials),
        ])
        .expect("a model");
    let worn = |name: &str| material(&model, name);

    let paint = worn("paint").coat.expect("a coat");
    let of_pictures = worn("worn").coat.expect("a coat");
    let steel = worn("steel").grain.expect("a grain");

    assert_eq!([paint.strength.factor, paint.roughness.factor], [0.8, 0.05]);
    assert_eq!(paint.strength.texture, None);
    assert_eq!(finish(worn("paint")), [0.0, 0.6]);

    assert_eq!(
        [of_pictures.strength.factor, of_pictures.roughness.factor],
        [1.0; 2]
    );
    assert!(of_pictures.strength.texture.is_some() && of_pictures.roughness.texture.is_some());

    let narrowed = (1.0_f32 - 0.9 * 0.8).sqrt();
    let across = finish(worn("steel"))[1].powi(2);
    let along = across + (1.0 - across) * steel.strength.factor.powi(2);

    assert!((across - 0.16 * narrowed).abs() < 1e-5);
    assert!((along - 0.16 / narrowed).abs() < 1e-5);
    assert!((steel.turned - FRAC_PI_2).abs() < 1e-6);

    for plain in ["plain", "mirror"] {
        assert_eq!((worn(plain).coat, worn(plain).grain), (None, None));
    }
}
