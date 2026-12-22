let says = "off";
let ran = 0.0;

fn each_step(seconds) {
    ran += seconds;
}

fn touches(other) {
    if other.person != () && says == "home" {
        tell(find("game"), says, ran);
    }
}

fn lets_go(other) {
    if other.person != () && says == "off" {
        tell(find("game"), says, ran);
    }
}
