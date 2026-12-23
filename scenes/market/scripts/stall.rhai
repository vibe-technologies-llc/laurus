let coins = 25;
let apples = 3;
let price = 2;
let who = "";

fn begins() {
    asks("eat-one", "KeyE, PadWest");
    asks("buy-one", "KeyB, PadNorth");
    greets(who);
}

fn each_frame(seconds) {
    if pressed("eat-one") { tell(me, "eat"); }
    if pressed("buy-one") { tell(me, "buy"); }
}

fn greets(who) {
    let greeting = find("greeting");

    greeting.words.key = if who == "" { "who.stranger" } else { "who.welcome" };
    greeting.words.given = given(#{ who: who });
}

fn told(what, with_it) {
    if what == "buy" && coins >= price && apples < 12 {
        coins -= price;
        apples += 1;
    }

    if what == "eat" && apples > 0 {
        apples -= 1;
    }

    if what == "name" {
        who = with_it.words.says;
        greets(who);
    }

    if what == "leave" {
        leave();
    }
}
