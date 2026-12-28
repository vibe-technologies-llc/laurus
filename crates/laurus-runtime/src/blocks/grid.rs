use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use laurus_asset::{Shipped, files, grid_of_metres};
use laurus_scene::{Material, MaterialFile};

pub const GRID: &str = "/shipped with laurus/grid/grid.toml";

const SHIPPED_AT: &str = "/shipped with laurus/grid";
const PICTURE: &str = "grid.png";
const ROUGHNESS: f32 = 0.75;

static BYTES: LazyLock<Vec<u8>> = LazyLock::new(grid_of_metres);

static KEPT_AT: LazyLock<PathBuf> = LazyLock::new(|| {
    let at = Path::new(SHIPPED_AT);
    let picture = Shipped {
        name: PICTURE,
        bytes: BYTES.len(),
        stored: &BYTES,
    };

    files::carry(at, [picture]);

    at.join(PICTURE)
});

pub fn material_of(file: &str) -> Option<MaterialFile> {
    (file == GRID).then(|| {
        MaterialFile::saying(Material {
            colour_picture: picture(),
            roughness: ROUGHNESS,
            ..Material::default()
        })
    })
}

pub fn found(file: &str) -> Option<PathBuf> {
    (file == picture()).then(|| KEPT_AT.clone())
}

pub fn is_shipped_with_laurus(file: &str) -> bool {
    file == GRID || file == picture()
}

fn picture() -> String {
    format!("{SHIPPED_AT}/{PICTURE}")
}
