let scene = "tests/desk.toml";

fn a_pace_is_chosen_by_its_button() {
    let paces = find("paces");

    claim_equal(paces.choice.chosen, "walk");
    click(find("run"));
    claim_equal(paces.choice.chosen, "run");
}

fn a_name_is_typed_into_the_field() {
    let name = find("name");

    click(name);
    write("Ada Lovelace");
    key("Backspace");
    claim_equal(name.words.says, "Ada Lovelac");
}
