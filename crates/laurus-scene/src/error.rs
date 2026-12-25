use crate::{keys::Unkeyed, nodes::Misread, part::Wrong};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this is not the text it should be written in")]
    NotText {
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("this is no laurus {kind}")]
    NotOfItsKind { kind: &'static str },
    #[error("this {kind} was written by a newer laurus, as version {held} where {known} is known")]
    FromTheFuture {
        kind: &'static str,
        held: u32,
        known: u32,
    },
    #[error("{key} of this {kind} is nothing it can be")]
    SaysWrong {
        kind: &'static str,
        key: &'static str,
    },
    #[error("the keys for the {channel} of {joint} make no sense: {why}")]
    JointUnkeyed {
        joint: String,
        channel: &'static str,
        why: Unkeyed,
    },
    #[error("the keys for the {swapped} of the piece {piece} make no sense: {why}")]
    PieceUnkeyed {
        piece: String,
        swapped: &'static str,
        why: Unkeyed,
    },
    #[error("the keys for the shape {shape} make no sense: {why}")]
    ShapeUnkeyed { shape: String, why: Unkeyed },
    #[error("what is said of the shape {shape} is no text of keys")]
    ShapeNotKeys { shape: String },
    #[error("{path} leads out of the folder of its project")]
    LeadsOut { path: String },
    #[error("{part} was written by something newer, as version {held} where {known} is known")]
    PartFromTheFuture {
        part: &'static str,
        held: u32,
        known: u32,
    },
    #[error("{text} is no id: small letters, digits and dashes make one")]
    NotAnId { text: String },
    #[error("{id} is written as something other than an entity")]
    NotAnEntity { id: String },
    #[error("{part} of {entity} is written as something other than a table")]
    NotAPart { entity: String, part: String },
    #[error("{part} of {entity} says something it cannot")]
    Wrong {
        entity: String,
        part: &'static str,
        #[source]
        source: Wrong,
    },
    #[error("{part} of {entity} says what only {meant} can: is it {meant} that is meant?")]
    SaidOfAnother {
        entity: String,
        part: &'static str,
        meant: &'static str,
        #[source]
        source: Wrong,
    },
    #[error("this nests its tables more than {deepest} deep")]
    NestedTooDeep { deepest: usize },
    #[error("a {kind} is not to be changed by a file laid over it")]
    NotToBeAltered { kind: String },
    #[error("{entity} belongs to {parent}, which is not in the scene")]
    NoSuchParent { entity: String, parent: String },
    #[error("{entity} stands more than {deepest} deep, or belongs to itself")]
    TooDeep { entity: String, deepest: usize },
    #[error("{id} says what changes in something placed here, and nothing is placed around it")]
    InsideNothing { id: String },
    #[error("{id} takes something away, which only what is inside something placed here can")]
    TakesAway { id: String },
    #[error("{file} is placed here and was not read")]
    NotRead { file: String },
    #[error("{file} is placed inside itself, or more than {deepest} deep")]
    InsideItself { file: String, deepest: usize },
    #[error("what is placed here comes to more than {most} entities")]
    TooMany { most: usize },
    #[error("{inner} inside {outer} has an id too long to be one")]
    TooLong { outer: String, inner: String },
    #[error("{text} is no outline: three corners or more make one")]
    TooFewCorners { text: String },
    #[error(
        "{word} in row {row} of a tilemap, column {column}, is no tile: a dot is, or a number with how it lies, as 12, 12r or 12mr"
    )]
    NotATile {
        row: usize,
        column: usize,
        word: String,
    },
    #[error("a tilemap holds more than {most} tiles")]
    TooManyTiles { most: usize },
    #[error("line {line} of a tilemap's kinds is no kind: a name that is no number is said first")]
    NotAKind { line: usize },
    #[error("{name} is how a turned tile is written, so no kind of tile may be called that")]
    KindNamedLikeATile { name: String },
    #[error(
        "line {line} of a tilemap's kinds does not say its first tile, or how many tiles its set is across"
    )]
    LaidOutFromNowhere { line: usize },
    #[error(
        "{word} in line {line} of a tilemap's kinds is no tile and its sides, as 5, 5r:n+e, 5:all or 5:alone"
    )]
    NotAMark { line: usize, word: String },
    #[error("{word} is no grid of tiles: square, isometric, hexagons and hexagons-flat are")]
    NoGridOfTiles { word: String },
    #[error(
        "{layout} in line {line} of a tilemap's kinds is no layout of tiles in a grid of {grid}"
    )]
    LayoutOfAnotherGrid {
        line: usize,
        layout: &'static str,
        grid: &'static str,
    },
    #[error(
        "{word} in line {line} of a tilemap's kinds joins at a side no tile has in a grid of {grid}"
    )]
    NoSideOfTheGrid {
        line: usize,
        word: String,
        grid: &'static str,
    },
    #[error(
        "{word} in line {line} of how a tilemap feels is felt by square tiles alone, and these are of a grid of {grid}: open and whole are for all"
    )]
    FeltBySquaresAlone {
        line: usize,
        word: String,
        grid: &'static str,
    },
    #[error("two kinds of a tilemap are called {name}")]
    KindTwice { name: String },
    #[error("{name} joins {other}, and no kind of the tilemap is called that")]
    JoinsNoKind { name: String, other: String },
    #[error("tile {tile} is both of {one} and of {other}")]
    TileOfTwoKinds {
        tile: u32,
        one: String,
        other: String,
    },
    #[error("a tilemap has more than {most} kinds of tiles")]
    TooManyKinds { most: usize },
    #[error("the kinds of a tilemap hold more than {most} tiles")]
    TooManyTilesOfKinds { most: usize },
    #[error(
        "{word} in line {line} of how a tilemap feels is nothing a tile can feel as: open, whole, platform, ladder, slope 0 1 and ceiling 0 1 are"
    )]
    NotAFeel { line: usize, word: String },
    #[error(
        "line {line} of how a tilemap feels leans by no two shares of a tile from 0 to 1, at its left and at its right"
    )]
    NotASlope { line: usize },
    #[error(
        "{word} in line {line} of how a tilemap feels is no tile, no run of them as 4-7 and none of its kinds"
    )]
    NoTileOrKind { line: usize, word: String },
    #[error("how tile {tile} of a tilemap feels is said twice")]
    TileFeltTwice { tile: u32 },
    #[error("how a tilemap feels is said of more than {most} tiles")]
    TooManyTilesFelt { most: usize },
    #[error("line {line} of a tilemap's cycles is no cycle: its tiles as 4-7 and a rate are")]
    NotACycle { line: usize },
    #[error("{word} in line {line} of a tilemap's cycles is no tile and no run of them as 4-7")]
    NoTileOfACycle { line: usize, word: String },
    #[error(
        "{word} in line {line} of a tilemap's cycles is no rate: tiles a second from {least} to {most} are"
    )]
    NotTurnedAt {
        line: usize,
        word: String,
        least: f32,
        most: f32,
    },
    #[error("line {line} of a tilemap's cycles goes through more than {most} tiles")]
    CycleTooLong { line: usize, most: usize },
    #[error("tile {tile} is in two of a tilemap's cycles")]
    TileOfTwoCycles { tile: u32 },
    #[error("a tilemap has more than {most} cycles")]
    TooManyCycles { most: usize },
    #[error("{text} is no corner of a shape: two numbers of metres, across and up, are")]
    NotACorner { text: String },
    #[error("a shape has more than {most} corners")]
    TooManyCorners { most: usize },
    #[error(
        "line {line} of a flipbook is no clip: a name, its frames as 0-7, a rate, maybe once and words as hit@4 are"
    )]
    NotAClip { line: usize },
    #[error(
        "{word} in line {line} of a flipbook is no run of frames: two numbers below {most} as 0-7 are"
    )]
    NotFrames {
        line: usize,
        word: String,
        most: u32,
    },
    #[error(
        "{word} in line {line} of a flipbook is no rate: frames a second from {least} to {most} are"
    )]
    NotARate {
        line: usize,
        word: String,
        least: f32,
        most: f32,
    },
    #[error(
        "{word} follows the rate in line {line} of a flipbook, where only once or words as hit@4 may"
    )]
    NotOnce { line: usize, word: String },
    #[error("{word} in line {line} of a flipbook is no word at a frame: one as hit@4 is")]
    NotAWordAtAFrame { line: usize, word: String },
    #[error(
        "{word} in line {line} of a flipbook is at a frame its clip of {from}-{to} does not show"
    )]
    WordOffItsClip {
        line: usize,
        word: String,
        from: u32,
        to: u32,
    },
    #[error("line {line} of a flipbook says more than {most} words")]
    TooManyWords { line: usize, most: usize },
    #[error("a flipbook has two clips called {name}")]
    ClipTwice { name: String },
    #[error("a flipbook holds more than {most} clips")]
    TooManyClips { most: usize },
    #[error(
        "number {number} of what was called anew is no two ids: what an entity of the scene was called and what it is called since"
    )]
    NotCalledAnew { number: usize },
    #[error("more than {most} entities of a scene were called anew")]
    TooManyCalledAnew { most: usize },
    #[error("this material says something it cannot")]
    MaterialSaysWrong {
        #[source]
        source: Wrong,
    },
    #[error("the values of this material are no table of names")]
    ValuesAreNoTable,
    #[error(
        "the value {name} is neither a number, three of them for a colour, true or false nor the name of a picture"
    )]
    ValueOfNoKind { name: String },
    #[error("an effect is made of its nodes alone, and this one says {field}")]
    EffectSaysMore { field: String },
    #[error("the nodes of this file are no table of names")]
    NodesAreNoTable,
    #[error("{field} of the node {node} cannot be: {why}")]
    NodeSaysWrong {
        node: String,
        field: String,
        why: Misread,
    },
    #[error("{field} of this {kind} cannot be: {why}")]
    FileSaysWrong {
        kind: &'static str,
        field: String,
        why: Misread,
    },
    #[error("{field} of {person} in this cast cannot be: {why}")]
    PersonSaysWrong {
        person: String,
        field: String,
        why: Misread,
    },
    #[error("{file} is a material made after itself")]
    MadeAfterItself { file: String },
    #[error("{file} is a material made after more than {deepest} others, one after another")]
    MadeAfterTooMany { file: String, deepest: usize },
    #[error(
        "{field} of the value {name} is nothing it can be: a value is a number, a colour or a switch, and its usual one lies in its range"
    )]
    SharedSaysWrong { name: String, field: &'static str },
    #[error("the value {name} says {field}, which none of its kind does")]
    SharedSaysMore { name: String, field: String },
    #[error("{key} is no value, since each stands under values")]
    SharedNotUnderValues { key: String },
    #[error(
        "{name} can name no value: letters, digits and dashes make a name, a letter comes first, and no two are called alike"
    )]
    NamesNoSharedValue { name: String },
    #[error("more than {most} values are shared")]
    TooManyShared { most: usize },
    #[error("two parts are called {part}")]
    RegisteredTwice { part: &'static str },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
