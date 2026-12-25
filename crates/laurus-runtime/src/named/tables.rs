use std::collections::BTreeMap;

use laurus_script::Said;

use super::{
    names_a_file,
    scripts::{How, lines_of, looks_like_a_file},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InATable {
    pub key: String,
    pub text: String,
    pub how: How,
}

fn files_under(key: &str, held: &str) -> (Vec<String>, How) {
    let mut words = key
        .rsplit('.')
        .filter(|word| word.parse::<usize>().is_err());

    let field = words.next();
    let part = words.next();

    let lines = lines_of(held);

    match part
        .zip(field)
        .and_then(|(part, field)| names_a_file(part, field))
    {
        Some(of) => (of.files_in(&lines.join("\n")), How::ToBeThere),
        None => (lines, How::AsAnyText),
    }
}

fn goes_through(said: &Said, key: &str, found: &mut Vec<InATable>) {
    let under = |name: &str| {
        if key.is_empty() {
            name.to_owned()
        } else {
            format!("{key}.{name}")
        }
    };

    match said {
        Said::Text(held) => {
            let (files, how) = files_under(key, held);

            found.extend(
                files
                    .into_iter()
                    .filter(|file| how == How::ToBeThere || looks_like_a_file(file))
                    .map(|text| InATable {
                        key: key.to_owned(),
                        text,
                        how,
                    }),
            );
        }

        Said::List(list) => {
            for (at, said) in list.iter().enumerate() {
                goes_through(said, &under(&at.to_string()), found);
            }
        }

        Said::Table(table) => goes_through_the_entries(table, &under, found),
        _ => {}
    }
}

fn goes_through_the_entries(
    table: &BTreeMap<String, Said>,
    under: &dyn Fn(&str) -> String,
    found: &mut Vec<InATable>,
) {
    for (name, said) in table {
        goes_through(said, &under(name), found);
    }
}

pub fn named_in_a_table(table: &Said) -> Vec<InATable> {
    let mut found = Vec::new();

    goes_through(table, "", &mut found);
    found
}

#[cfg(test)]
mod tests {
    use super::{InATable, named_in_a_table};
    use crate::{named::scripts::How, project_tables::table_in};

    #[test]
    fn a_text_that_looks_like_a_file_is_named_under_its_key_and_surely_only_under_a_field() {
        let table = table_in(
            "rows = [{ model.file = \"a.glb\" }]\nbare = \"b.glb\"\nsays = \"not a file.\"\n",
        )
        .expect("a table");
        let named = |key: &str, text: &str, how| InATable {
            key: key.to_owned(),
            text: text.to_owned(),
            how,
        };

        assert_eq!(
            named_in_a_table(&table),
            [
                named("bare", "b.glb", How::AsAnyText),
                named("rows.0.model.file", "a.glb", How::ToBeThere),
            ]
        );
    }
}
