use bevy_ecs::world::World;
use rhai::Dynamic;

use crate::{
    error::Where,
    shown::{Showing, Shown},
};

const LONGEST_TOLD: usize = 200;

pub fn line_at(text: &str, at: Where) -> String {
    at.line
        .checked_sub(1)
        .and_then(|line| text.lines().nth(line))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn in_a_line(Shown { says, within, .. }: &Shown) -> String {
    if within.is_empty() {
        return says.clone();
    }

    let within: Vec<String> = within
        .iter()
        .map(|held| format!("{}: {}", held.name, in_a_line(held)))
        .collect();

    format!("{says} ({})", within.join(", "))
}

pub fn told(world: &World, held: &Dynamic) -> String {
    cut_short(in_a_line(&Showing::over(world).shows("", held)))
}

pub fn cut_short(said: String) -> String {
    match said.char_indices().nth(LONGEST_TOLD) {
        Some((end, _)) => format!("{}…", &said[..end]),
        None => said,
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::world::World;
    use rhai::Dynamic;

    use super::{line_at, told};
    use crate::error::Where;

    #[test]
    fn a_line_is_told_without_what_it_is_set_in_by_and_none_past_the_end() {
        let text = "fn opens() {\n    claim(1 > 2);\n}";

        assert_eq!(line_at(text, Where { line: 2, column: 5 }), "claim(1 > 2);");
        assert_eq!(line_at(text, Where { line: 9, column: 1 }), "");
        assert_eq!(line_at(text, Where::default()), "");
    }

    #[test]
    fn what_holds_others_is_told_with_them_and_is_cut_where_it_is_long() {
        let world = World::new();
        let few = Dynamic::from(vec![Dynamic::from(1_i64), Dynamic::from("two")]);
        let many = Dynamic::from(vec![Dynamic::from("a long word"); 50]);

        assert_eq!(told(&world, &few), "2 items (0: 1, 1: \"two\")");
        assert_eq!(told(&world, &many).chars().count(), 201);
    }
}
