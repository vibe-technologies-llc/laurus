use crate::gltf::document::{MaterialExtensions, TextureInfo};

const FARTHEST: f32 = 1e3;
const LEAST_LOST_A_METRE: f32 = 1e-3;
const MOST_FORWARD: f32 = 0.99;
const LEAST_LEFT: f32 = 1e-6;

pub struct Scatters {
    pub metres: [f32; 3],
    pub share: f32,
    pub texture_of_the_share: Option<TextureInfo>,
    pub forward: f32,
    pub gives_back: [f32; 3],
}

fn goes_on_after_a_turn(gives_back: f32) -> f32 {
    let back = gives_back.clamp(0.0, 1.0);
    let kept = 4.09712 + 4.20863 * back - (9.59217 + 41.6808 * back + 17.7126 * back * back).sqrt();

    (1.0 - kept * kept).clamp(0.0, 1.0)
}

impl Scatters {
    pub fn of(extensions: &MaterialExtensions) -> Option<Self> {
        let scattering = extensions.volume_scatter.as_ref()?;
        let through = &extensions.diffuse_transmission;
        let volume = &extensions.volume;

        let share = through.diffuse_transmission_factor.clamp(0.0, 1.0);
        let gives_back = scattering
            .multiscatter_color_factor
            .map(|part| part.clamp(0.0, 1.0));
        let after_metres = volume.attenuation_distance;
        let is_filled =
            volume.thickness_factor > 0.0 && after_metres.is_finite() && after_metres > 0.0;

        if !is_filled || share <= 0.0 || gives_back == [0.0; 3] {
            return None;
        }

        let forward = scattering
            .scatter_anisotropy
            .clamp(-MOST_FORWARD, MOST_FORWARD);

        Some(Self {
            metres: std::array::from_fn(|colour| {
                let left = volume.attenuation_color[colour].clamp(LEAST_LEFT, 1.0);
                let meets = -left.ln() / after_metres;
                let turns = meets * goes_on_after_a_turn(gives_back[colour]);

                let lost = (meets - turns) + turns * (1.0 - forward);

                (1.0 / lost.max(LEAST_LOST_A_METRE)).min(FARTHEST)
            }),
            share,
            texture_of_the_share: through.diffuse_transmission_texture,
            forward,
            gives_back,
        })
    }

    pub fn colours(&self, own: [f32; 4]) -> [f32; 4] {
        let [red, green, blue, alpha] = own;

        let mut mixed = [red, green, blue];

        for (part, back) in mixed.iter_mut().zip(self.gives_back) {
            *part += (back - *part) * self.share;
        }

        let [red, green, blue] = mixed;

        [red, green, blue, alpha]
    }
}
