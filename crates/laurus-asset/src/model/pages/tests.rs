use std::sync::Arc;

use laurus_core::Seen;
use laurus_fuzz::Scratch;

use super::{
    BYTES_OF_A_DIGEST, BYTES_OF_A_LENGTH, Begun, Paged, Pages, all_first_then_each, sealed,
};
use crate::{
    clusters::tests::{closed_shapes, drawn, eyes, in_a_hierarchy, open_edges, places_of},
    error::Error,
    library::shelf::MODELS,
    model::{
        Mesh, Model,
        tests::{
            BYTES_OF_NO_LEVELS, BYTES_OF_NO_PIECES, BYTES_OF_NO_SHEEN, BYTES_OF_NO_SKULLS,
            BYTES_OF_NO_SLOTS, BYTES_OF_NOTHING_POLISHED, BYTES_OF_NOTHING_SAID_OF_THEIR_STUFF,
            BYTES_OF_NOTHING_THAT_SEEPS, before_any_came_in_pages, before_any_had_a_sheen,
            before_any_was_of_pieces, before_any_was_polished, before_light_seeped,
            before_pieces_broke_further, before_slots_were_named, before_stuff_was_told,
            pressed_before_any_came_in_pages, with_a_hierarchy,
        },
    },
    packed::{Reader, Writer},
    pressed::{pressed_not_at_all, unpressed},
    rig::Skull,
    stored::{Kind, write_stored},
    tidied::Place,
};

fn whole_in(bytes: &[u8]) -> Option<(Vec<u8>, usize)> {
    let length = usize::try_from(u64::from_le_bytes(*bytes.first_chunk()?)).ok()?;
    let end = length.checked_add(BYTES_OF_A_LENGTH)?;
    let head = bytes.get(BYTES_OF_A_LENGTH..end)?;

    end.checked_add(BYTES_OF_A_DIGEST)
        .filter(|end| *end <= bytes.len())?;

    Some((head.to_vec(), end))
}

fn with_the_digests_of_its_pages(head: &[u8], pages: &[u8]) -> Option<Vec<u8>> {
    let mut whole = unpressed(Kind::Model, head).ok()?;

    let mut reader = Reader::new(Kind::Model, &whole);

    Model::read(&mut reader).ok()?;

    let mut leaves = reader.each(super::read_leaves).ok()?;

    let bytes_of_their_stuff = reader.bytes_left();

    let bytes_of_the_leaves = |leaves: &[super::Leaves]| {
        let mut writer = Writer::default();

        writer.each(leaves, super::write_leaves);
        writer.done()
    };
    let of_their_stuff = whole.split_off(whole.len().checked_sub(bytes_of_their_stuff)?);
    let before = whole
        .len()
        .checked_sub(bytes_of_the_leaves(&leaves).len())?;

    let kept: Vec<Vec<u64>> = leaves
        .iter()
        .map(|leaves| leaves.sheets.iter().map(|sheet| sheet.kept).collect())
        .collect();
    let mut left = pages;
    let mut is_changed = false;

    for (mesh, page, bytes) in all_first_then_each(&kept) {
        let (own, rest) = left.split_at_checked(usize::try_from(bytes).ok()?)?;
        let digest = *blake3::hash(own).as_bytes();
        let said = &mut leaves[mesh].sheets[page].digest;

        is_changed |= *said != digest;
        *said = digest;
        left = rest;
    }

    whole.truncate(before);
    whole.extend_from_slice(&bytes_of_the_leaves(&leaves));
    whole.extend_from_slice(&of_their_stuff);

    is_changed.then(|| pressed_not_at_all(&whole))
}

pub fn with_right_digests(bytes: &[u8]) -> Vec<u8> {
    let Some((head, end)) = whole_in(bytes) else {
        return bytes.to_vec();
    };

    let pages = &bytes[end + BYTES_OF_A_DIGEST..];
    let head = with_the_digests_of_its_pages(&head, pages).unwrap_or(head);

    [sealed(&head), pages.to_vec()].concat()
}

fn alone(mesh: Mesh) -> Model {
    Model {
        materials: with_a_hierarchy().materials,
        textures: with_a_hierarchy().textures,
        edged: with_a_hierarchy().edged,
        meshes: vec![mesh],
        ..Model::default()
    }
}

fn in_pages(model: &Model) -> Paged {
    Paged::held(&model.pressed()).expect("what was pressed")
}

fn only(paged: &Paged) -> &Pages {
    paged
        .pages
        .iter()
        .flatten()
        .next()
        .expect("a mesh that comes in pages")
}

fn places_drawn(mesh: &Mesh, seen: &Seen) -> impl Iterator<Item = [Place; 3]> {
    drawn(mesh, seen)
        .into_iter()
        .map(|triangle| places_of(mesh, triangle))
}

#[test]
fn a_model_comes_back_from_its_pages_as_it_was_to_the_last_bit() {
    let mut models: Vec<Model> = closed_shapes()
        .into_iter()
        .map(|(_, mesh)| alone(in_a_hierarchy(mesh)))
        .collect();

    models.push(with_a_hierarchy());

    for model in models {
        let back = Model::unpressed(&model.pressed()).expect("what was pressed");

        assert!(back == model);
    }
}

#[test]
fn a_mesh_begun_with_any_of_its_pages_is_closed_however_it_is_cut() {
    for (name, mesh) in closed_shapes() {
        let mesh = in_a_hierarchy(mesh);
        let paged = in_pages(&alone(mesh.clone()));
        let pages = only(&paged);
        let mut triangles = 0;

        assert_eq!(pages.count(), mesh.count_of_pages(), "{name}");

        for count in 1..=pages.count() {
            let begun = pages.begun_with(count).expect("a beginning");
            let covering = begun.triangles();

            assert!(begun == mesh.begun_with(count), "{name} {count}");
            assert_eq!(pages.stages()[count - 1].covers as usize, covering);
            assert!(covering > triangles, "{name} {count}");

            triangles = covering;

            for seen in eyes() {
                assert!(
                    open_edges(places_drawn(&begun, &seen)).is_empty(),
                    "{name} {count} {seen:?}"
                );
            }
        }

        assert!(pages.count() > 3, "{name}");
        assert!(pages.begun_with(pages.count()).expect("all of it") == mesh);
    }
}

#[test]
fn a_page_does_not_much_more_than_double_what_is_drawn_without_it() {
    const MOST_TIMES_FINER: f64 = 2.6;

    for (name, mesh) in closed_shapes() {
        let mesh = in_a_hierarchy(mesh);
        let paged = in_pages(&alone(mesh));
        let stages = only(&paged).stages();

        for pair in stages.windows(2) {
            let times = f64::from(pair[1].covers) / f64::from(pair[0].covers);

            assert!(times < MOST_TIMES_FINER, "{name} {times} {stages:?}");
        }
    }
}

#[test]
fn what_a_page_brings_is_off_by_no_more_than_the_page_before_it() {
    for (name, mesh) in closed_shapes() {
        let paged = in_pages(&alone(in_a_hierarchy(mesh.clone())));
        let pages = only(&paged);
        let stages = pages.stages();
        let errors: Vec<f32> = stages
            .iter()
            .filter_map(|stage| Some(stage.brings?.error))
            .collect();

        assert_eq!(errors.len() + 1, stages.len());
        assert!(errors.windows(2).all(|pair| pair[1] <= pair[0]), "{name}");
        assert_eq!(pages.count_off_by_at_most(0.0), stages.len());
        assert_eq!(pages.count_off_by_at_most(errors[0]), 1);
        assert_eq!(pages.count_off_by_at_most(errors[1]), 2);
    }
}

#[test]
fn a_damaged_page_is_refused_and_every_page_before_it_is_read() {
    let scratch = Scratch::made();
    let model = with_a_hierarchy();
    let mut bytes = model.pressed();

    let last = bytes.len() - 1;

    bytes[last] ^= 1;

    let path = scratch.write("damaged", &bytes);
    let paged = Paged::read(&path, 0, bytes.len() as u64)
        .expect("a file that is there")
        .expect("a sound head");
    let pages = only(&paged);

    assert!(matches!(
        pages.begun_with(pages.count()),
        Err(Error::Damaged { .. })
    ));
    assert!(matches!(paged.whole(), Err(Error::Damaged { .. })));

    for count in 1..pages.count() {
        assert!(pages.begun_with(count).expect("sound pages") == model.meshes[1].begun_with(count));
    }

    let begun = paged
        .begun(&|_, _, pages| pages.count() - 1)
        .expect("a model");

    assert_eq!(begun.placings, model.placings);
    assert!(begun.meshes[0] == model.meshes[0]);
}

#[test]
fn a_model_stored_before_any_came_in_pages_is_stepped_up_and_read() {
    const COOKED_AS: [u32; 2] = [13, 5];

    let scratch = Scratch::made();
    let path = scratch.path("older");
    let model = with_a_hierarchy();
    let older = [
        COOKED_AS.map(u32::to_le_bytes).concat(),
        pressed_before_any_came_in_pages(model.clone()),
    ]
    .concat();
    let steps = &MODELS.steps[..MODELS.steps.len() - 9];

    write_stored(&path, Kind::Model, steps, &older).expect("a stored model");

    let paged = MODELS.in_pages(&path).expect("a model of an older shape");

    assert!(paged.pages.iter().all(Option::is_none));
    assert!(paged.whole().expect("all of it") == before_any_came_in_pages(model.clone()));
    assert!(
        MODELS
            .looked_into(&path, Model::unpressed)
            .expect("a model")
            == before_any_came_in_pages(model)
    );
}

#[test]
fn a_model_cut_short_or_with_another_head_is_refused() {
    let bytes = with_a_hierarchy().pressed();
    let mut altered = bytes.clone();

    altered[BYTES_OF_A_LENGTH + 40] ^= 1;

    assert!(Model::unpressed(&altered).is_err());

    for length in (0..bytes.len()).step_by(61) {
        assert!(Model::unpressed(&bytes[..length]).is_err(), "{length}");
    }
}

#[test]
fn a_model_dressed_otherwise_has_the_pages_of_what_stands_in() {
    let mut model = with_a_hierarchy();

    let own = model.meshes[1].clone();

    model.meshes[1].pages.truncate(1);
    model.alternates.push(own.clone());
    model.variants[0].worn[0].mesh = 1;
    model.variants[0].worn[0].instead = Some(1);

    let paged = in_pages(&model);
    let mut begun = Begun {
        model: paged.begun(&|_, _, _| 1).expect("a model"),
        pages: paged.pages,
    };

    assert_eq!(begun.pages[1].as_ref().map(|pages| pages.count()), Some(2));
    assert_eq!(begun.wears("red"), Ok(()));

    let pages = begun.pages[1].as_ref().expect("the pages of the other");

    assert_eq!(begun.pages.len(), begun.model.meshes.len());
    assert!(pages.begun_with(pages.count()).expect("all of it") == own);
    assert_eq!(
        begun.model.meshes[1].triangles(),
        own.begun_with(1).triangles()
    );
}

fn pressed_without_the_last(bytes: usize, model: &Model) -> Vec<u8> {
    let pressed = model.pressed();
    let (head, end) = whole_in(&pressed).expect("a sealed head");
    let mut whole = unpressed(Kind::Model, &head).expect("a head");

    whole.truncate(whole.len() - bytes);

    [
        &sealed(&pressed_not_at_all(&whole)),
        &pressed[end + BYTES_OF_A_DIGEST..],
    ]
    .concat()
}

pub fn pressed_before_stuff_was_told(model: Model) -> Vec<u8> {
    pressed_without_the_last(
        BYTES_OF_NOTHING_SAID_OF_THEIR_STUFF,
        &before_stuff_was_told(model),
    )
}

pub fn pressed_before_slots_were_named(model: Model) -> Vec<u8> {
    pressed_without_the_last(BYTES_OF_NO_SLOTS, &before_slots_were_named(model))
}

pub fn pressed_before_pieces_broke_further(model: Model) -> Vec<u8> {
    pressed_without_the_last(BYTES_OF_NO_LEVELS, &before_pieces_broke_further(model))
}

pub fn pressed_before_any_had_a_sheen(model: Model) -> Vec<u8> {
    pressed_without_the_last(BYTES_OF_NO_SHEEN, &before_any_had_a_sheen(model))
}

pub fn pressed_before_light_seeped(model: Model) -> Vec<u8> {
    pressed_without_the_last(BYTES_OF_NOTHING_THAT_SEEPS, &before_light_seeped(model))
}

pub fn pressed_before_any_was_polished(model: Model) -> Vec<u8> {
    pressed_without_the_last(BYTES_OF_NOTHING_POLISHED, &before_any_was_polished(model))
}

pub fn pressed_before_any_head_was_measured(model: Model) -> Vec<u8> {
    pressed_without_the_last(BYTES_OF_NO_SKULLS, &before_any_was_of_pieces(model))
}

pub fn pressed_before_any_was_of_pieces(model: Model) -> Vec<u8> {
    pressed_without_the_last(BYTES_OF_NO_PIECES, &before_any_was_of_pieces(model))
}

fn stepped_up(cooked_as: [u32; 2], steps_since: usize, older: &[u8]) -> Model {
    let scratch = Scratch::made();
    let path = scratch.path("older");
    let steps = &MODELS.steps[..MODELS.steps.len() - steps_since];
    let older = [&cooked_as.map(u32::to_le_bytes).concat(), older].concat();

    write_stored(&path, Kind::Model, steps, &older).expect("a stored model");

    MODELS
        .in_pages(&path)
        .and_then(|paged| paged.whole())
        .expect("a model of an older shape")
}

#[test]
fn a_model_stored_before_it_was_told_what_it_is_made_of_is_stepped_up_and_read() {
    let model = with_a_hierarchy();
    let whole = stepped_up([14, 5], 8, &pressed_before_stuff_was_told(model.clone()));

    assert!(whole == before_stuff_was_told(model.clone()));
    assert!(whole != model);
}

#[test]
fn a_model_stored_before_its_slots_were_named_is_stepped_up_and_calls_them_by_number() {
    let model = with_a_hierarchy();
    let whole = stepped_up([15, 5], 7, &pressed_before_slots_were_named(model.clone()));

    assert!(whole == before_slots_were_named(model.clone()));

    assert_eq!([model.slot(0), model.slot(1)], ["Bark", "material 2"]);
    assert_eq!([whole.slot(0), whole.slot(1)], ["material 1", "material 2"]);
    assert_eq!(whole.slots_of_its_own(), 0..2);
}

#[test]
fn a_model_stored_before_its_pieces_broke_further_is_stepped_up_with_pieces_that_never_do() {
    let model = with_a_hierarchy();
    let whole = stepped_up(
        [17, 5],
        6,
        &pressed_before_pieces_broke_further(model.clone()),
    );

    assert!(whole == before_pieces_broke_further(model.clone()));

    assert_eq!(model.chips.len(), 2);
    assert_eq!(whole.chips.len(), 1);
    assert_eq!(whole.chips[0].breaks_into, 0);
}

#[test]
fn a_model_stored_before_any_had_a_sheen_is_stepped_up_and_has_none() {
    let model = with_a_hierarchy();
    let whole = stepped_up([18, 5], 5, &pressed_before_any_had_a_sheen(model.clone()));

    assert!(whole == before_any_had_a_sheen(model.clone()));
    assert!(whole != model);
}

#[test]
fn a_model_stored_before_light_seeped_in_any_is_stepped_up_and_it_seeps_in_none() {
    let model = with_a_hierarchy();
    let whole = stepped_up([19, 5], 4, &pressed_before_light_seeped(model.clone()));

    assert!(whole == before_light_seeped(model.clone()));
    assert!(whole != model);
}

#[test]
fn a_model_stored_before_any_had_a_coat_or_a_grain_is_stepped_up_and_has_neither() {
    let model = with_a_hierarchy();
    let whole = stepped_up([20, 5], 3, &pressed_before_any_was_polished(model.clone()));

    assert!(whole == before_any_was_polished(model.clone()));
    assert!(whole != model);
}

#[test]
fn a_model_stored_before_any_head_was_measured_is_stepped_up_with_none() {
    let mut model = before_any_was_of_pieces(with_a_hierarchy());

    Arc::make_mut(&mut model.rig).skulls = vec![Skull {
        joint: 1,
        round: 0.1,
        reaches: 0.25,
    }];

    let now = Model::unpressed(&model.pressed()).expect("a model with a head");
    let mut unmeasured = model.clone();

    Arc::make_mut(&mut unmeasured.rig).skulls.clear();

    let whole = stepped_up(
        [21, 5],
        2,
        &pressed_before_any_head_was_measured(unmeasured.clone()),
    );

    assert!(now == model);
    assert!(whole == unmeasured);
}

#[test]
fn a_model_stored_before_any_was_of_cut_out_pieces_is_stepped_up_and_has_none() {
    let model = with_a_hierarchy();
    let whole = stepped_up([22, 5], 1, &pressed_before_any_was_of_pieces(model.clone()));

    assert!(whole == before_any_was_of_pieces(model.clone()));
    assert!(whole != model);
}
