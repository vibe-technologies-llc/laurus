let coins = 0;
let coins_there_are = 3;
let says_after_the_flag = "";

fn each_frame(seconds) {
    let says = `Coins: ${coins} of ${coins_there_are}`;

    if says_after_the_flag != "" {
        says = says_after_the_flag;
    }

    if me.words.says != says {
        me.words.says = says;
    }
}

fn told(what, with_it) {
    if what == "coin" {
        coins += 1;
        says_after_the_flag = "";
    } else if what == "flag" {
        if coins == coins_there_are {
            says_after_the_flag = "You made it!";
        } else {
            says_after_the_flag = `The flag waits: ${coins} of ${coins_there_are} coins`;
        }
    }
}
