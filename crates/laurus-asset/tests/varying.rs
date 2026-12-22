use laurus_asset::{Error, Mesh, NoSuchVariant, Part, Worn};
use serde_json::{Value, json};

use crate::importing::Bench;

const VARIED: &str = include_str!("varied.gltf");

fn varied(changed: impl FnOnce(&mut Value)) -> String {
    let mut document: Value = serde_json::from_str(VARIED).expect("a document");

    changed(&mut document);

    document.to_string()
}

fn farthest_across(mesh: &Mesh) -> f32 {
    mesh.corners
        .as_chunks()
        .0
        .iter()
        .map(|corner| mesh.grid.unpacked(corner).at[0])
        .fold(0.0, f32::max)
}

#[test]
fn a_variant_shares_the_mesh_it_only_paints_and_brings_its_own_where_it_lies_otherwise() {
    let model = Bench::set_up().model(VARIED).expect("a model");

    let names: Vec<&str> = model
        .variants
        .iter()
        .map(|variant| variant.name.as_str())
        .collect();
    let [as_made, painted, turned, unnamed] = &model.variants[..] else {
        panic!("{:?}", model.variants);
    };

    assert_eq!(names, ["as made", "painted", "turned", "variant 4"]);
    assert_eq!([model.meshes.len(), model.alternates.len()], [1, 1]);
    assert!(as_made.worn.is_empty());
    assert_eq!(painted.worn, unnamed.worn);
    assert_eq!(
        painted.worn,
        [Worn {
            mesh: 0,
            material: 1,
            instead: None
        }]
    );
    assert_eq!(
        turned.worn,
        [Worn {
            mesh: 0,
            material: 2,
            instead: Some(0)
        }]
    );
    assert!(!model.alternates[0].hierarchy.clusters.is_empty());
}

#[test]
fn a_model_wearing_a_variant_has_its_materials_and_its_coordinates_at_the_same_places() {
    let bench = Bench::set_up();
    let as_made = bench.model(VARIED).expect("a model");

    let wearing = |name| {
        let mut model = as_made.clone();

        let found = model.wears(name);

        (found, model)
    };

    let (found, painted) = wearing("painted");

    assert_eq!(found, Ok(()));
    assert_eq!(painted.meshes[0].material, 1);
    assert_eq!(painted.meshes[0].corners, as_made.meshes[0].corners);

    let (found, turned) = wearing("turned");

    assert_eq!(found, Ok(()));
    assert_eq!(turned.meshes[0].material, 2);
    assert_eq!(turned.placings, as_made.placings);
    assert!((farthest_across(&as_made.meshes[0]) - 1.0).abs() < 0.01);
    assert!((farthest_across(&turned.meshes[0]) - 3.0).abs() < 0.01);

    let (found, unknown) = wearing("of gold");

    assert_eq!(found, Err(NoSuchVariant));
    assert!(unknown == as_made);
}

#[test]
fn a_variant_that_names_what_the_document_does_not_have_is_refused_by_its_part() {
    let mapping = "/meshes/0/primitives/0/extensions/KHR_materials_variants/mappings/1";
    let refused = |field: &str, wrong: Value| {
        let text = varied(|document| {
            document.pointer_mut(mapping).expect("a mapping")[field] = wrong;
        });

        Bench::set_up().model(&text).expect_err("a wrong mapping")
    };

    let no_material = refused("material", json!(9));
    let no_variant = refused("variants", json!([1, 7]));

    assert!(
        matches!(
            no_material,
            Error::Missing {
                part: Part::Material,
                index: 9
            }
        ),
        "{no_material:?}"
    );
    assert!(
        matches!(
            no_variant,
            Error::Missing {
                part: Part::Variant,
                index: 7
            }
        ),
        "{no_variant:?}"
    );
}

#[test]
fn a_model_with_variants_is_read_from_its_library_as_it_was_cooked() {
    let bench = Bench::set_up();

    let cooked = bench.model(VARIED).expect("a model");
    let read = bench.model(VARIED).expect("the same model");

    assert!(cooked == read);
}
