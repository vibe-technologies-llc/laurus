use std::path::Path;

pub const EXTENSION_OF_FIGURES: &str = "figure";
pub const EXTENSIONS_OF_MODELS: [&str; 5] = ["gltf", "glb", "fbx", "obj", EXTENSION_OF_FIGURES];
pub const MOST_PIECES_OF_A_FIGURE: usize = 64;
pub const FARTHEST_ORDER_OF_A_PIECE: i32 = 1000;
pub const EXTENSIONS_OF_ASEPRITE: [&str; 2] = ["aseprite", "ase"];

fn ends_in_one_of(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

pub fn is_named_as_a_model(path: &Path) -> bool {
    ends_in_one_of(path, &EXTENSIONS_OF_MODELS)
}

pub fn is_named_as_a_figure(path: &Path) -> bool {
    ends_in_one_of(path, &[EXTENSION_OF_FIGURES])
}

pub fn is_named_as_aseprite(path: &Path) -> bool {
    ends_in_one_of(path, &EXTENSIONS_OF_ASEPRITE)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{is_named_as_a_model, is_named_as_aseprite};

    #[test]
    fn a_model_is_told_by_its_extension_however_its_letters_are_written() {
        for named in ["a.glb", "a b/c.GLTF", "Scan.OBJ", "walk.Fbx", "a.mtl.obj"] {
            assert!(is_named_as_a_model(Path::new(named)), "{named}");
        }

        for other in [
            "glb",
            ".obj",
            "a.obj/b",
            "a.objx",
            "a.fbm",
            "a.mtl",
            "a.glb.png",
        ] {
            assert!(!is_named_as_a_model(Path::new(other)), "{other}");
        }
    }

    #[test]
    fn a_file_of_aseprite_is_told_by_either_of_its_extensions() {
        for named in ["hero.aseprite", "a b/hero.ASE", "hero.png.ase"] {
            assert!(is_named_as_aseprite(Path::new(named)), "{named}");
        }

        for other in ["ase", ".ase", "hero.ase/a", "hero.aseprite.png", ""] {
            assert!(!is_named_as_aseprite(Path::new(other)), "{other}");
        }
    }
}
