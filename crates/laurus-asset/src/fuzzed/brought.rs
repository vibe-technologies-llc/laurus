use std::{fs, path::Path};

use laurus_fuzz::{Fuzzer, Scratch, Verdict};

use super::{imports, pngs, stays_inside};
use crate::{
    brought::beside::{Beside, Found},
    fbx::binary::as_binary,
    figure::{
        Figure,
        tests::{PERSON, drawn_in},
    },
};

const SOLID: &str = "\
# a corner cut off, in two groups
mtllib worn.mtl
v 0 0 0
v 1 0 0
v 1 1 0 0.5 0.25 1
v 0 1 0
v 0.5 0.4 -1e1
vt 0 0
vt 1.5 -1
vt 1 1 0
vn 0 0 1
vn 0.6 0 0.8
g front
usemtl leaf
s 1
f 1/1/1 2/2/1 5/3/2 3/3/1 4/1/2
g back low
usemtl steel
s off
f -4// -1// -5//
f 1 2 \\
 5
";
const PARTED: &str = "\
mtllib nowhere.mtl worn.mtl
o one
v 700000 10 0
v 700001 10 0
v 700001 11 0
v 700000 11 0
f 1 2 3 4
s 4
f 4 3 2
o two
usemtl leaf
f 1 2 3
l 1 2
";
const TRIANGLE: &str = "\
mtllib worn.mtl
v 0 0 0
v 1 0 0
v 0 1 0
vt 0 0
vt 1 0
vt 0 1
usemtl steel
f 1/1 2/2 3/3
usemtl leaf
f 3/3 2/2 1/1
";
const SMALL_FBX: &str = include_str!("../../tests/brought/small.fbx");
const PICTURE_OF_THE_FBX: &str = "checks.png";
const WORN: &str = "\
newmtl leaf
Kd 0.2 0.4 0.6
map_Kd -o 0.5 1 -s 2 2 a.png
map_d -imfchan m b.png
Ns 120
Ks 0.5 0.5 0.5
bump -bm 0.4 -clamp on b.png
illum 2
newmtl steel
Pr 0.3
Pm 1
map_RMA textures/a.png
norm b.png
Ke 1 2 0
Ni 1.4
Tr 0.2
Ps 0.1 0.2 0.3
Pc 1
";

fn around(scratch: &Scratch) {
    fs::create_dir_all(scratch.path("textures")).expect("a folder");

    let pictures = pngs();

    scratch.write("a.png", &pictures[0]);
    scratch.write("b.png", &pictures[2]);
    scratch.write("textures/a.png", &pictures[1]);
}

#[test]
fn an_obj_of_any_text_is_a_model_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("scene.obj");
    let shelved = scratch.path("library");

    around(&scratch);
    scratch.write("worn.mtl", WORN.as_bytes());

    let words = [
        "f 1 2 3\n",
        "f 1/2/3 2/3/1 3/1/2 4/1/1 5/2/2 1/1/1\n",
        "v 1 2 3\n",
        "v 1e30 -1e30 1e30\n",
        "vn 0 0 0\n",
        "vt 1e20 0\n",
        "o x\n",
        "g y z\n",
        "s 1\n",
        "s 0\n",
        "usemtl leaf\n",
        "usemtl\n",
        "mtllib ../up.mtl\n",
        "\\\n",
        "\r",
        "//",
        "-1",
        "0",
        "4294967296",
        "-9223372036854775808",
        "1e39",
        "1e-45",
        "nan",
        "inf",
        ".",
        "\t",
    ];

    Fuzzer::of_text([SOLID, PARTED], words).texts(|text| {
        fs::write(&path, text).expect("a scratch file");

        imports(&path, &shelved)
    });
}

#[test]
fn materials_of_any_text_are_worn_by_an_obj_that_stands_as_it_was() {
    let scratch = Scratch::made();
    let path = scratch.write("scene.obj", TRIANGLE.as_bytes());
    let shelved = scratch.path("library");

    around(&scratch);

    let words = [
        "newmtl steel\n",
        "map_Pr a.png\n",
        "map_Pm b.png\n",
        "map_ORM a.png\n",
        "map_Ns b.png\n",
        "map_Ks a.png\n",
        "map_Ke a.png\n",
        "map_Ps b.png\n",
        "refl a.png\n",
        "disp a.png\n",
        "../a.png",
        "-o",
        "-s",
        "-mm 0 1",
        "-bm",
        "-imfchan r",
        "-clamp on",
        "1e39",
        "-1",
        "1e30",
        "nan",
        "spectral",
        "Kd",
        "Ks",
        "Ns 0\n",
        "Ni",
        "d -halo 0.5\n",
        "Tf 0 0 0\n",
        "# Blender",
    ];

    Fuzzer::of_text([WORN], words).texts(|text| {
        scratch.write("worn.mtl", text.as_bytes());

        let read = imports(&path, &shelved);

        assert!(matches!(read, Verdict::Taken), "{text}");
        read
    });
}

#[test]
fn a_figure_of_any_text_is_a_model_or_refused_and_written_as_the_same() {
    let scratch = Scratch::made();
    let path = drawn_in(&scratch);
    let shelved = scratch.path("library");

    let words = [
        "joints = [\"root\"]\n",
        "under = \"fore\"\n",
        "at = [1e30, -1]\n",
        "at = [0, 0]\n",
        "turned = 90\n",
        "order = -3\n",
        "within = [0, 0, 4294967295, 1]\n",
        "slice = \"a\"\n",
        "frame = 1\n",
        "size = [0, 0]\n",
        "pivot = [nan, inf]\n",
        "normals = \"person.png\"\n",
        "glow = \"../up.png\"\n",
        "[joints.a]\n",
        "[pieces.a]\n",
        "[pieces.hand.others.nothing]\n",
        "1e308",
        "-1",
    ];

    Fuzzer::of_text([PERSON], words).texts(|text| {
        if let Ok(figure) = Figure::read(text) {
            let written = figure.written().expect("a figure as text");

            assert_eq!(Figure::read(&written).expect("a figure again"), figure);
        }

        fs::write(&path, text).expect("a scratch file");

        imports(&path, &shelved)
    });
}

#[test]
fn a_picture_of_any_name_is_found_inside_the_folder_or_nowhere() {
    let scratch = Scratch::made();

    fs::create_dir_all(scratch.path("kit")).expect("a folder");
    scratch.write("up.png", &pngs()[0]);
    scratch.write("kit/a picture.png", &pngs()[0]);

    let beside = Beside::of(&scratch.path("kit/scene.fbx"));
    let kit = scratch.path("kit");
    let names = [
        "a picture.png",
        "C:\\work\\kit\\a picture.tif",
        "/work/kit/A Picture.PNG",
    ];

    Fuzzer::of_text(names, ["..", "/", "\\", ".", "up.png", "\0", "C:", "é"]).texts(|name| {
        match beside.picture(name) {
            Found::At(path) => {
                let within = path.strip_prefix(&kit).expect("a path in the folder");

                assert!(
                    stays_inside(within) && within != Path::new(""),
                    "{name}: {}",
                    path.display()
                );
                assert!(path.is_file());

                Verdict::Taken
            }

            Found::OfAKindNotRead | Found::Nowhere => Verdict::REFUSED,
        }
    });
}

#[test]
fn an_fbx_of_any_bytes_is_a_model_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("scene.fbx");
    let shelved = scratch.path("library");

    scratch.write(PICTURE_OF_THE_FBX, &pngs()[0]);

    let seeds = [
        as_binary(SMALL_FBX),
        include_bytes!("../../tests/brought/laid.fbx").to_vec(),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        fs::write(&path, bytes).expect("a scratch file");

        imports(&path, &shelved)
    });
}

#[test]
fn an_fbx_of_any_text_is_a_model_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("scene.fbx");
    let shelved = scratch.path("library");

    scratch.write(PICTURE_OF_THE_FBX, &pngs()[0]);

    let words = [
        "100",
        "101",
        "200",
        "201",
        "300",
        "501",
        "511",
        "610",
        "C: \"OO\",202,200\n",
        "C: \"OO\",200,202\n",
        "C: \"OO\",100,205\n",
        "C: \"OP\",401,301, \"3dsMax|Parameters|roughness_map\"\n",
        "C: \"OP\",401,300, \"TransparentColor\"\n",
        "C: \"OP\",610,200, \"Lcl Scaling\"\n",
        "Vertices: *3 { a: 1,2,3 }\n",
        "PolygonVertexIndex: *3 { a: 0,1,-3 }\n",
        "Indexes: *1 { a: 4000000000 }\n",
        "P: \"RotationOrder\", \"enum\", \"\", \"\",6\n",
        "P: \"UnitScaleFactor\", \"double\", \"\", \"\",0\n",
        "P: \"LocalStop\", \"KTime\", \"Time\", \"\",9223372036854775807\n",
        "P: \"UVSwap\", \"bool\", \"\", \"\",1\n",
        "ByPolygon",
        "ByVertice",
        "ByEdge",
        "AllSame",
        "Direct",
        "IndexToDirect",
        "FBXVersion: 6100\n",
        "7.1.0",
        "*1000000000",
        "9223372036854775807",
        "-9223372036854775808",
        "46186158000",
        "1e308",
        "1e39",
        "1e-45",
        "-0",
        "nan",
        "1.#INF",
        "2147483648",
    ];

    Fuzzer::of_text([SMALL_FBX], words).texts(|text| {
        fs::write(&path, text).expect("a scratch file");

        imports(&path, &shelved)
    });
}
