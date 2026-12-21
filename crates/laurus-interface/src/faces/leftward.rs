use std::ops::Range;

use cosmic_text::LayoutGlyph;

struct Atom {
    glyphs: Vec<usize>,
    of: Range<usize>,
    left: f32,
    right: f32,
    level: u8,
}

impl Atom {
    fn of(index: usize, glyph: &LayoutGlyph) -> Self {
        Self {
            glyphs: vec![index],
            of: glyph.start..glyph.end,
            left: glyph.x,
            right: glyph.x + glyph.w,
            level: glyph.level.number(),
        }
    }

    fn takes(&mut self, index: usize, glyph: &LayoutGlyph) {
        self.glyphs.push(index);
        self.left = self.left.min(glyph.x);
        self.right = self.right.max(glyph.x + glyph.w);
    }

    const fn runs_left(&self) -> bool {
        self.level % 2 == 1
    }

    const fn is_followed_by(&self, next: &Self) -> bool {
        self.of.end == next.of.start && self.level == next.level
    }
}

fn atoms_of(glyphs: &[LayoutGlyph]) -> Vec<Atom> {
    let mut atoms: Vec<Atom> = Vec::new();

    for (index, glyph) in glyphs.iter().enumerate() {
        match atoms
            .last_mut()
            .filter(|last| last.of == (glyph.start..glyph.end))
        {
            Some(last) => last.takes(index, glyph),
            None => atoms.push(Atom::of(index, glyph)),
        }
    }

    atoms.sort_by_key(|atom| atom.of.start);

    atoms
}

pub fn each_after_the_one_before(mut glyphs: Vec<LayoutGlyph>) -> Vec<LayoutGlyph> {
    let atoms = atoms_of(&glyphs);

    for run in atoms.chunk_by(Atom::is_followed_by) {
        let is_in_order = run.is_sorted_by(|one, next| next.left <= one.left);

        if is_in_order || !run[0].runs_left() {
            continue;
        }

        let mut right = run.iter().map(|atom| atom.right).fold(f32::MIN, f32::max);

        for atom in run {
            let along = right - atom.right;

            for index in &atom.glyphs {
                glyphs[*index].x += along;
            }

            right -= atom.right - atom.left;
        }
    }

    glyphs
}
