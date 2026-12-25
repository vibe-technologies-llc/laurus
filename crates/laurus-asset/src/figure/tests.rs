use std::{collections::BTreeMap, fs, path::PathBuf};

use glam::{Vec2, Vec3};
use laurus_core::BYTES_OF_A_CORNER;
use laurus_fuzz::Scratch;

use super::{
    Counted, Figure, Hinge, Hung, Misdrawn, Number, Sheet, Shown,
    atlas::{APART, Atlas, Cutting, seen_in},
    bent::{MOST_CELLS, bends_of, cells_of, shares_at},
};
use crate::{
    aseprite::tests::with_a_slice,
    brought::{imported, links_of, name_of_a_model},
    error::Error,
    library::Library,
    model::{Cut, Model},
    picture::{Picture, as_png},
    rig::{NO_PICTURE, PICTURE_AT_REST},
};

pub const PERSON: &str = r#"
laurus = "figure"
version = 1

pixels_a_metre = 10.0
nearest = true

[pictures.sheet]
file = "person.png"

[joints.root]
at = [0, 0]

[joints.upper]
under = "root"
at = [0, 1]

[joints.fore]
under = "upper"
at = [1, 0]

[pieces.arm]
joints = ["upper", "fore"]
order = 2
shows = { picture = "sheet", within = [0, 0, 10, 10], pivot = [0, 0.5], size = [2, 0.5] }

[pieces.hand]
joints = ["fore"]
order = 3
shows = { picture = "sheet", within = [10, 0, 10, 10], pivot = [0, 0] }

[pieces.hand.others.shut]
picture = "sheet"
within = [0, 0, 4, 4]
"#;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const CLEAR: [u8; 4] = [0; 4];

fn person_drawn() -> Picture {
    let texel = |across: u32, down: u32| match (across, down) {
        (0..10, _) => RED,
        (12..16, 2..8) => GREEN,
        _ => CLEAR,
    };

    Picture {
        width: 20,
        height: 10,
        pixels: (0..10)
            .flat_map(|down| (0..20).map(move |across| texel(across, down)))
            .collect(),
    }
}

pub fn drawn_in(scratch: &Scratch) -> PathBuf {
    scratch.write(
        "person.png",
        &as_png(&person_drawn()).expect("a picture as a PNG"),
    );
    scratch.write("person.figure", PERSON.as_bytes())
}

fn made(path: &std::path::Path, scratch: &Scratch) -> Result<Model, Error> {
    imported(path, &Library::in_folder(scratch.path("library"))).map(|cooked| cooked.it)
}

fn misdrawn(change: impl FnOnce(&mut Figure)) -> Misdrawn {
    let mut figure = Figure::read(PERSON).expect("a figure");

    change(&mut figure);

    let why = figure.is_sound().expect_err("a figure that is not sound");
    let written = figure.written().expect("a figure as text");

    assert!(matches!(
        Figure::read(&written),
        Err(Error::Misdrawn { why: read }) if read == why
    ));

    why
}

fn places_of(model: &Model, triangle: [u32; 3]) -> [Vec2; 3] {
    let mesh = &model.meshes[0];
    let corners = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>().0;

    triangle.map(|corner| {
        let [across, up, toward] = mesh.grid.unpacked(&corners[corner as usize]).position;

        assert!(toward.abs() < 1e-4);

        Vec2::new(across, up)
    })
}

fn reach_of_row(model: &Model, row: u16) -> [Vec2; 2] {
    let mesh = &model.meshes[0];
    let holds = mesh.held_by();

    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|triangle| holds[triangle[0] as usize].joints[0] == row)
        .flat_map(|triangle| places_of(model, *triangle))
        .fold(
            [Vec2::INFINITY, Vec2::NEG_INFINITY],
            |[least, most], place| [least.min(place), most.max(place)],
        )
}

#[test]
fn a_figure_is_written_and_read_as_the_same() {
    let figure = Figure::read(PERSON).expect("a figure");

    let again = Figure::read(&figure.written().expect("a figure as text")).expect("a figure");

    assert_eq!(again, figure);
    assert_eq!(figure.pieces["hand"].others.len(), 1);
    assert_eq!(figure.joints["fore"].under.as_deref(), Some("upper"));
}

#[test]
fn what_is_no_figure_or_of_a_later_laurus_is_refused_and_told_apart() {
    let of =
        |begins: &str| Figure::read(&PERSON.replace("laurus = \"figure\"\nversion = 1", begins));

    assert!(matches!(
        of("laurus = \"scene\"\nversion = 1"),
        Err(Error::NotNamedAsAFigure)
    ));
    assert!(matches!(
        of("laurus = \"figure\"\nversion = 0"),
        Err(Error::NotNamedAsAFigure)
    ));
    assert!(matches!(
        of("laurus = \"figure\"\nversion = 2"),
        Err(Error::FigureFromTheFuture { held: 2, known: 1 })
    ));
    assert!(matches!(
        of("laurus = \"figure\"\nversion = 1\nspine = 3"),
        Err(Error::NotAFigure { .. })
    ));
    assert!(matches!(Figure::read("= 3"), Err(Error::NotAFigure { .. })));
}

#[test]
fn whatever_does_not_hold_together_is_named() {
    let owned = str::to_owned;

    assert_eq!(misdrawn(|it| it.pieces.clear()), Misdrawn::NoPieces);
    assert_eq!(
        misdrawn(|it| it.pixels_a_metre = 0.0),
        Misdrawn::OutOfRange {
            of: owned("figure"),
            what: Number::PixelsAMetre
        }
    );
    assert_eq!(
        misdrawn(|it| {
            it.joints.get_mut("root").expect("a joint").under = Some(owned("fore"));
        }),
        Misdrawn::HungFromItself { of: owned("root") }
    );
    assert_eq!(
        misdrawn(|it| {
            it.joints.get_mut("root").expect("a joint").under = Some(owned("tail"));
        }),
        Misdrawn::HungFromNothing {
            of: owned("root"),
            under: owned("tail")
        }
    );
    assert_eq!(
        misdrawn(|it| it.pieces.get_mut("arm").expect("a piece").joints.reverse()),
        Misdrawn::BendsAcross {
            piece: owned("arm"),
            joint: owned("upper")
        }
    );
    assert_eq!(
        misdrawn(|it| it.joints.get_mut("fore").expect("a joint").at = [0.0; 2]),
        Misdrawn::BendsAboutOnePoint {
            piece: owned("arm"),
            joint: owned("fore")
        }
    );
    assert_eq!(
        misdrawn(|it| it.pieces.get_mut("arm").expect("a piece").joints.clear()),
        Misdrawn::HangsNowhere {
            piece: owned("arm")
        }
    );
    assert_eq!(
        misdrawn(|it| {
            let hand = it.pieces.get_mut("hand").expect("a piece");

            hand.others
                .insert(owned(PICTURE_AT_REST), hand.shows.clone());
        }),
        Misdrawn::CalledAsEvery {
            piece: owned("hand"),
            name: owned(PICTURE_AT_REST)
        }
    );
    assert_eq!(
        misdrawn(|it| {
            it.pieces.get_mut("hand").expect("a piece").shows.slice = Some(owned("palm"));
        }),
        Misdrawn::CutTwice {
            piece: owned("hand")
        }
    );
    assert_eq!(
        misdrawn(|it| {
            it.joints.insert(owned("a: b"), Hinge::default());
        }),
        Misdrawn::Unnamed {
            name: owned("a: b")
        }
    );
    assert_eq!(
        misdrawn(|it| {
            it.joints
                .extend((0..200).map(|number| (format!("bone {number}"), Hinge::default())));
        }),
        Misdrawn::TooMany {
            what: Counted::Joints,
            most: 128
        }
    );

    for file in ["../person.png", "/person.png", "", "a/../../b.png"] {
        assert_eq!(
            misdrawn(|it| {
                it.pictures.get_mut("sheet").expect("a picture").glow = Some(owned(file));
            }),
            Misdrawn::LeadsOut { file: owned(file) }
        );
    }
}

#[test]
fn what_is_seen_of_a_picture_is_the_box_around_what_is_not_clear() {
    let picture = person_drawn();

    assert_eq!(seen_in(&picture, [10, 0, 10, 10]), Some([12, 2, 4, 6]));
    assert_eq!(seen_in(&picture, [13, 5, 7, 5]), Some([13, 5, 3, 3]));
    assert_eq!(seen_in(&picture, [16, 0, 4, 10]), None);
}

#[test]
fn an_atlas_holds_each_apart_with_its_edge_drawn_out_around_it() {
    let picture = person_drawn();
    let atlas = Atlas::of(&[[4, 6], [10, 10]]).expect("an atlas");

    let areas = [[12, 2, 4, 6], [0, 0, 10, 10]];
    let drawn = atlas.drawn(
        areas.map(|area| {
            Some(Cutting {
                picture: &picture,
                area,
            })
        }),
        CLEAR,
    );
    let at = |across: u32, down: u32| drawn.pixels[(down * drawn.width + across) as usize];

    let [[left, top], [other_left, other_top]] = [atlas.places[0], atlas.places[1]];

    let are_apart = left >= other_left + 10 + 2 * APART
        || other_left >= left + 4 + 2 * APART
        || top >= other_top + 10 + 2 * APART
        || other_top >= top + 6 + 2 * APART;

    assert!(are_apart);
    assert_eq!([drawn.width % 4, drawn.height % 4], [0, 0]);
    assert_eq!(at(left - APART, top - APART), GREEN);
    assert_eq!(at(left + 3 + APART, top + 5 + APART), GREEN);
    assert_eq!(at(other_left - APART, other_top), RED);
}

#[test]
fn what_cannot_lie_in_one_picture_is_refused() {
    assert!(matches!(
        Atlas::of(&[[16_384, 4]]),
        Err(Misdrawn::TooLarge { .. })
    ));
    assert!(matches!(
        Atlas::of(&[[8_000, 8_000]; 5]),
        Err(Misdrawn::TooLarge { .. })
    ));
}

#[test]
fn a_bend_is_shared_half_and_half_at_its_joint_and_goes_over_smoothly_around_it() {
    let bends = bends_of(&[Vec2::ZERO, Vec2::X], 0.5);
    let shares = |across: f32| {
        let [upper, lower, ..] = shares_at(Vec2::new(across, 0.1), &bends);

        [upper, lower]
    };

    assert_eq!(shares(0.75), [1.0, 0.0]);
    assert_eq!(shares(0.875), [0.84375, 0.15625]);
    assert_eq!(shares(1.0), [0.5, 0.5]);
    assert_eq!(shares(1.25), [0.0, 1.0]);
}

#[test]
fn the_shares_of_a_piece_of_four_joints_add_up_to_one_everywhere() {
    let joints = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.5]].map(Vec2::from);
    let bends = bends_of(&joints, 0.8);

    for step in 0..400 {
        let at = Vec2::new((step % 20) as f32, (step / 20) as f32) * 0.15 - 0.5;
        let shares = shares_at(at, &bends);

        assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!(shares.iter().all(|share| (0.0..=1.0).contains(share)));
    }

    assert_eq!(shares_at(joints[0], &bends), [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_bent_piece_is_cut_along_its_bones_and_into_no_more_than_it_may() {
    let axes = [Vec2::X, Vec2::Y];
    let bends = bends_of(&[Vec2::ZERO, Vec2::X], 0.5);
    let askew = bends_of(&[Vec2::ZERO, Vec2::ONE], 0.01);

    assert_eq!(cells_of(Vec2::new(2.0, 0.5), axes, &bends), [16, 1]);
    assert_eq!(cells_of(Vec2::new(2.0, 0.5), axes, &[]), [1, 1]);

    let [across, up] = cells_of(Vec2::new(4.0, 4.0), axes, &askew);

    assert!(across * up <= MOST_CELLS && across * up > MOST_CELLS / 2);
}

#[test]
fn a_figure_is_a_model_of_one_mesh_that_hangs_from_its_joints() {
    let scratch = Scratch::made();
    let path = drawn_in(&scratch);

    let model = made(&path, &scratch).expect("a model of a figure");
    let rig = &model.rig;

    let names: Vec<&str> = rig.joints[..3]
        .iter()
        .map(|joint| joint.name.as_str())
        .collect();
    let [arm, hand] = [&rig.pieces[0], &rig.pieces[1]];

    assert_eq!(names, ["root", "upper", "fore"]);
    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].material, 0);
    assert_eq!(model.materials[0].cut, Cut::Below(0.5));
    assert_eq!([arm.name.as_str(), &hand.name], ["arm", "hand"]);
    assert_eq!([arm.joint, hand.joint], [1, 2]);
    assert_eq!([arm.order, hand.order], [2, 3]);
    assert_eq!([arm.pictures.len(), hand.pictures.len()], [1, 2]);
    assert_eq!([arm.pictures[0].first, arm.pictures[0].rows], [0, 2]);
    assert_eq!([hand.pictures[1].first, hand.pictures[1].rows], [3, 1]);
    assert_eq!(rig.skins[0].joints, [1, 2, 2, 2]);
    assert_eq!(hand.picture_named("shut"), Some(Some(1)));
    assert_eq!(hand.picture_named(NO_PICTURE), Some(None));
    assert_eq!(hand.picture_named("open"), None);
}

#[test]
fn a_piece_lies_where_its_pivot_and_its_joint_say_cut_to_what_is_seen() {
    let scratch = Scratch::made();
    let path = drawn_in(&scratch);

    let model = made(&path, &scratch).expect("a model of a figure");
    let [least, most] = reach_of_row(&model, 2);

    assert!(least.abs_diff_eq(Vec2::new(1.2, 1.2), 1e-3), "{least}");
    assert!(most.abs_diff_eq(Vec2::new(1.6, 1.8), 1e-3), "{most}");
}

#[test]
fn the_nearest_piece_is_drawn_first_and_a_piece_of_one_joint_is_two_triangles() {
    let scratch = Scratch::made();
    let path = drawn_in(&scratch);

    let model = made(&path, &scratch).expect("a model of a figure");
    let mesh = &model.meshes[0];
    let holds = mesh.held_by();

    let rows: Vec<u16> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|triangle| holds[triangle[0] as usize].joints[0])
        .collect();

    assert!(rows[..4].iter().all(|row| [2, 3].contains(row)));
    assert!(rows[4..].iter().all(|row| [0, 1].contains(row)));
    assert_eq!(rows.len(), 4 + 2 * 16);
}

#[test]
fn a_figure_comes_back_out_of_the_library_as_it_was_made() {
    let scratch = Scratch::made();
    let path = drawn_in(&scratch);

    let fresh = made(&path, &scratch).expect("a model of a figure");
    let kept = made(&path, &scratch).expect("the same out of the library");

    assert!(fresh == kept);
    assert_eq!(kept.rig.pieces.len(), 2);
}

#[test]
fn a_figure_is_another_once_its_picture_is() {
    let scratch = Scratch::made();
    let path = drawn_in(&scratch);
    let before = name_of_a_model(&path).expect("a name");

    fs::write(scratch.path("person.png"), b"longer or shorter").expect("another picture");

    assert_ne!(name_of_a_model(&path).expect("a name"), before);
    assert_eq!(
        links_of(&path).expect("what it names"),
        [scratch.path("person.png")]
    );
}

#[test]
fn a_slice_of_aseprite_is_cut_out_and_turned_about_its_own_pivot() {
    let scratch = Scratch::made();

    scratch.write(
        "drawn.aseprite",
        &with_a_slice("palm", [10, 20], ([2, 4], [6, 8]), [3, 6]),
    );

    let figure = Figure {
        pixels_a_metre: 10.0,
        pictures: [(
            "sheet".to_owned(),
            Sheet {
                file: "drawn.aseprite".to_owned(),
                ..Sheet::default()
            },
        )]
        .into(),
        joints: [("root".to_owned(), Hinge::default())].into(),
        pieces: [(
            "hand".to_owned(),
            Hung {
                joints: vec!["root".to_owned()],
                shows: Shown {
                    picture: "sheet".to_owned(),
                    slice: Some("palm".to_owned()),
                    ..Shown::default()
                },
                ..Hung::default()
            },
        )]
        .into(),
        ..Figure::default()
    };
    let path = scratch.path("hand.figure");

    figure.keep(&path).expect("a figure is kept");

    let model = made(&path, &scratch).expect("a model of a figure");
    let [least, most] = reach_of_row(&model, 0);

    assert!(least.abs_diff_eq(Vec2::new(-0.3, -0.2), 1e-3), "{least}");
    assert!(most.abs_diff_eq(Vec2::new(0.3, 0.6), 1e-3), "{most}");

    let begun = Figure::of_a_picture(&scratch.path("drawn.aseprite")).expect("a figure begun");

    assert_eq!(begun.pieces.len(), 1);
    assert_eq!(begun.pieces["palm"].shows.slice.as_deref(), Some("palm"));
    assert_eq!(begun.joints["palm"].under.as_deref(), Some("root"));
}

#[test]
fn a_figure_begun_of_a_loose_picture_has_a_piece_for_each_part_of_it() {
    let scratch = Scratch::made();

    drawn_in(&scratch);

    let figure = Figure::of_a_picture(&scratch.path("person.png")).expect("a figure begun");
    let path = scratch.path("begun.figure");

    figure.keep(&path).expect("a figure is kept");

    let model = made(&path, &scratch).expect("a model of a figure");

    assert_eq!(figure.pieces.len(), 2);
    assert_eq!(model.rig.pieces.len(), 2);
}

#[test]
fn what_is_cut_from_nowhere_is_refused_as_it_is_drawn() {
    let scratch = Scratch::made();

    drawn_in(&scratch);

    let refused = |change: &dyn Fn(&mut Shown)| {
        let mut figure = Figure::read(PERSON).expect("a figure");

        change(&mut figure.pieces.get_mut("hand").expect("a piece").shows);

        let path = scratch.path("broken.figure");

        figure.keep(&path).expect("a figure is kept");

        match made(&path, &scratch) {
            Err(Error::Misdrawn { why }) => why,
            other => panic!("{:?}", other.map(|_| ())),
        }
    };
    let picture = || "sheet".to_owned();

    assert_eq!(
        refused(&|shown| shown.within = Some([16, 0, 5, 5])),
        Misdrawn::CutBeyond { picture: picture() }
    );
    assert_eq!(
        refused(&|shown| shown.within = Some([u32::MAX, 0, 5, 5])),
        Misdrawn::CutBeyond { picture: picture() }
    );
    assert_eq!(
        refused(&|shown| shown.within = Some([16, 0, 4, 5])),
        Misdrawn::NothingSeen { picture: picture() }
    );
    assert_eq!(
        refused(&|shown| shown.frame = Some(1)),
        Misdrawn::NoSuchFrame {
            picture: picture(),
            frame: 1
        }
    );
    assert_eq!(
        refused(&|shown| {
            shown.within = None;
            shown.slice = Some("palm".to_owned());
        }),
        Misdrawn::NoSuchSlice {
            picture: picture(),
            slice: "palm".to_owned()
        }
    );
}

#[test]
fn a_joint_is_renamed_wherever_it_is_named() {
    let mut figure = Figure::read(PERSON).expect("a figure");

    assert!(figure.renames_a_joint("upper", "shoulder"));
    assert!(!figure.renames_a_joint("fore", "shoulder"));

    assert_eq!(figure.joints["fore"].under.as_deref(), Some("shoulder"));
    assert_eq!(figure.pieces["arm"].joints, ["shoulder", "fore"]);
    assert_eq!(figure.is_sound(), Ok(()));
}

fn a_limb() -> Figure {
    let mut figure = Figure::read(PERSON).expect("a figure");

    figure.joints.get_mut("upper").expect("a joint").turned = 90.0;
    figure
}

#[test]
fn a_joint_hung_from_another_stays_where_it_stood_and_never_hangs_from_itself() {
    let mut figure = a_limb();

    figure.hangs_a_joint_from("fore", None);

    assert_eq!(figure.joints["fore"].under, None);
    assert_eq!(figure.joints["fore"].at, [0.0, 2.0]);
    assert_eq!(figure.joints["fore"].turned.to_bits(), 90.0_f64.to_bits());

    figure.hangs_a_joint_from("fore", Some("upper"));

    assert_eq!(figure.joints["fore"], a_limb().joints["fore"]);

    figure.hangs_a_joint_from("root", Some("fore"));

    assert_eq!(figure, a_limb());
    assert_eq!(figure.joints_it_may_hang_from("upper"), ["root"]);
    assert_eq!(figure.joints_it_may_hang_from("fore"), ["root", "upper"]);
}

#[test]
fn a_piece_hung_from_another_joint_stays_where_it_lay() {
    let mut figure = a_limb();

    figure.hangs_a_piece_from("hand", vec!["root".to_owned()]);

    let hand = &figure.pieces["hand"];

    assert_eq!(hand.joints, ["root"]);
    assert_eq!(hand.at, [0.0, 2.0]);
    assert_eq!(hand.turned.to_bits(), 90.0_f64.to_bits());
}

#[test]
fn a_joint_moved_alone_leaves_all_that_hangs_from_it_where_it_was() {
    let mut figure = a_limb();

    figure.moves_a_joint_alone("upper", [0.0, 1.5], 0.0);

    assert_eq!(figure.joints["upper"].at, [0.0, 1.5]);
    assert_eq!(figure.joints["fore"].at, [0.0, 0.5]);
    assert_eq!(figure.joints["fore"].turned.to_bits(), 90.0_f64.to_bits());
    assert_eq!(figure.pieces["arm"].at, [0.0, -0.5]);
    assert_eq!(figure.pieces["arm"].turned.to_bits(), 90.0_f64.to_bits());
    assert_eq!(figure.pieces["hand"], a_limb().pieces["hand"]);
}

#[test]
fn a_joint_taken_out_hands_what_hung_from_it_to_the_one_above() {
    let mut figure = a_limb();

    figure.removes_a_joint("fore");

    assert_eq!(figure.pieces["arm"].joints, ["upper"]);
    assert_eq!(figure.pieces["hand"].joints, ["upper"]);
    assert_eq!(figure.pieces["hand"].at, [1.0, 0.0]);
    assert_eq!(figure.is_sound(), Ok(()));

    figure.removes_a_joint("upper");
    figure.removes_a_joint("root");

    assert!(figure.joints.is_empty());
    assert_eq!(
        figure.is_sound(),
        Err(Misdrawn::HangsNowhere {
            piece: "arm".to_owned()
        })
    );
}

#[test]
fn a_joint_added_is_called_as_no_other_is() {
    let mut figure = a_limb();

    assert_eq!(
        figure.adds_a_joint_under(Some("fore")).as_deref(),
        Some("joint")
    );
    assert_eq!(figure.adds_a_joint_under(None).as_deref(), Some("joint 2"));
    assert_eq!(figure.joints["joint"].under.as_deref(), Some("fore"));
    assert_eq!(figure.is_sound(), Ok(()));
}

#[test]
fn what_two_changed_of_a_figure_is_both_unless_that_holds_no_more() {
    let before = a_limb();
    let mut mine = before.clone();
    let mut theirs = before.clone();

    mine.joints.get_mut("fore").expect("a joint").at = [2.0, 0.0];
    theirs.pieces.get_mut("hand").expect("a piece").order = 9;
    theirs.nearest = false;

    let both = mine.taking_what_changed(&before, &theirs);

    assert_eq!(both.joints["fore"].at, [2.0, 0.0]);
    assert_eq!(both.pieces["hand"].order, 9);
    assert!(!both.nearest);

    theirs.joints.remove("root");
    theirs.joints.get_mut("upper").expect("a joint").under = None;
    mine.joints.get_mut("fore").expect("a joint").under = Some("root".to_owned());
    mine.pieces.get_mut("arm").expect("a piece").joints = vec!["upper".to_owned()];

    assert_eq!(mine.taking_what_changed(&before, &theirs), mine);
}

#[test]
fn a_straight_limb_of_a_figure_bends_within_its_plane() {
    let scratch = Scratch::made();
    let path = drawn_in(&scratch);
    let body = "\n[pieces.body]\njoints = [\"root\"]\nshows = { picture = \"sheet\", within = [0, 0, 4, 4] }\n";
    let text = PERSON
        .replace(
            "[pieces.arm]",
            "[joints.hand]\nunder = \"fore\"\nat = [1, 0]\n\n[pieces.arm]",
        )
        .replace("joints = [\"fore\"]", "joints = [\"hand\"]")
        + body;

    fs::write(&path, text).expect("a figure");

    let rig = made(&path, &scratch).expect("a model").rig;
    let [fore, hand] = ["fore", "hand"].map(|joint| rig.joint_named(joint).expect("a joint"));

    let mut stands = rig.stands(&[]);

    let to = Vec3::from(stands[hand].translation) + Vec3::new(-0.6, 0.2, 0.0);

    rig.leads(
        &mut stands,
        (hand, rig.led(hand, &rig.sides(&BTreeMap::new()))),
        to,
    );

    let [bend, end] = [fore, hand].map(|joint| Vec3::from(stands[joint].translation));

    assert!(end.distance(to) < 1e-3, "{end} {to}");
    assert!(bend.z.abs() < 1e-5, "{bend}");
    assert!(
        stands
            .iter()
            .all(|stands| stands.z_axis.abs_diff_eq(glam::Vec3A::Z, 1e-5))
    );
}
