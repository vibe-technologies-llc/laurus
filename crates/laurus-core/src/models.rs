use std::path::Path;

pub const EXTENSIONS_OF_MODELS: [&str; 4] = ["gltf", "glb", "fbx", "obj"];

pub fn is_named_as_a_model(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS_OF_MODELS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::is_named_as_a_model;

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
}
