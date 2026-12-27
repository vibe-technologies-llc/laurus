use std::ops::Range;

use crate::token::{Sort, tokens_in};

pub const USE: &str = "use";
const ESCAPES: char = '\\';
const QUOTES: [char; 2] = ['"', '`'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub file: String,
    pub span: Range<usize>,
}

fn named_by(text: &str) -> Option<&str> {
    QUOTES
        .iter()
        .find_map(|quote| text.strip_prefix(*quote)?.strip_suffix(*quote))
        .filter(|file| !file.is_empty() && !file.contains([ESCAPES, '\n']))
}

pub fn used_in(source: &str) -> Vec<Used> {
    let code: Vec<_> = tokens_in(source)
        .into_iter()
        .filter(|token| token.sort != Sort::Remark)
        .collect();

    code.windows(2)
        .filter(|pair| {
            pair[0].sort == Sort::Keyword
                && &source[pair[0].span.clone()] == USE
                && pair[1].sort == Sort::Text
        })
        .filter_map(|pair| {
            let span = pair[1].span.clone();
            let file = named_by(&source[span.clone()])?.to_owned();

            Some(Used { file, span })
        })
        .collect()
}

pub fn calls(source: &str, verb: &str) -> bool {
    let code: Vec<_> = tokens_in(source)
        .into_iter()
        .filter(|token| token.sort != Sort::Remark)
        .collect();

    code.windows(2).any(|pair| {
        pair[0].sort != Sort::Text
            && &source[pair[0].span.clone()] == verb
            && source[pair[1].span.clone()].starts_with('(')
    })
}

#[cfg(test)]
mod tests {
    use super::{calls, used_in};
    use crate::files_used_by;

    const BROKEN: &str = "use \"helps.rhai\";
// use \"not-this.rhai\";
let said = \"use this\";
fn begins() { let use_it = 1; use /* and */ `more/steps.rhai`;
use 4; use \"\"; use \"a\\\\b\"; use \"never closed";

    #[test]
    fn the_files_a_script_uses_are_found_where_they_are_named_in_a_text_that_does_not_read() {
        let used = used_in(BROKEN);

        let files: Vec<_> = used.iter().map(|used| used.file.as_str()).collect();
        let spans: Vec<_> = used.iter().map(|used| &BROKEN[used.span.clone()]).collect();

        assert_eq!(files, ["helps.rhai", "more/steps.rhai"]);
        assert_eq!(spans, ["\"helps.rhai\"", "`more/steps.rhai`"]);
        assert!(files_used_by(BROKEN).is_empty());
    }

    #[test]
    fn a_call_is_told_from_a_name_in_a_remark_or_a_text() {
        let heard = "fn begins() { what_is_heard /* now */ (); }";
        let unheard = "// what_is_heard();\nlet said = \"what_is_heard()\"; let what_is_heard = 1;";

        assert!(calls(heard, "what_is_heard"));
        assert!(!calls(unheard, "what_is_heard"));
    }
}
