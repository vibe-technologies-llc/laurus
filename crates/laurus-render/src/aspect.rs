#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aspect {
    Colour,
    MirroredColour,
    Roughness,
    Normals,
    Facing,
    Glow,
    Distance,
    Motion,
    Triangles,
    Levels,
    ClustersHeld,
    TexturesHeld,
    Objects,
    Light,
    Reflections,
    Sun,
    Memory,
    Fresh,
    Rays,
    Reference,
}

impl Aspect {
    pub const ALL: [Self; 20] = [
        Self::Colour,
        Self::MirroredColour,
        Self::Roughness,
        Self::Normals,
        Self::Facing,
        Self::Glow,
        Self::Distance,
        Self::Motion,
        Self::Triangles,
        Self::Levels,
        Self::ClustersHeld,
        Self::TexturesHeld,
        Self::Objects,
        Self::Light,
        Self::Reflections,
        Self::Sun,
        Self::Memory,
        Self::Fresh,
        Self::Rays,
        Self::Reference,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Colour => "colour",
            Self::MirroredColour => "mirrored-colour",
            Self::Roughness => "roughness",
            Self::Normals => "normals",
            Self::Facing => "facing",
            Self::Glow => "glow",
            Self::Distance => "distance",
            Self::Motion => "motion",
            Self::Triangles => "triangles",
            Self::Levels => "levels",
            Self::ClustersHeld => "clusters-held",
            Self::TexturesHeld => "textures-held",
            Self::Objects => "objects",
            Self::Light => "light",
            Self::Reflections => "reflections",
            Self::Sun => "sun",
            Self::Memory => "memory",
            Self::Fresh => "fresh",
            Self::Rays => "rays",
            Self::Reference => "reference",
        }
    }

    pub const fn in_a_shader(self) -> u32 {
        self as u32
    }
}
