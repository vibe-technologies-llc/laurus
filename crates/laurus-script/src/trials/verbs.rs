use crate::verb::{Gives, Refusal, Refuses, Takes, Verb};

const ACTION: &[(&str, Takes)] = &[("action", Takes::Text)];

const fn heard_in_a_test(
    (name, takes, gives): (&'static str, &'static [(&'static str, Takes)], Gives),
    refuses: &'static [Refuses],
    (says, example): (&'static str, &'static str),
) -> Verb {
    Verb {
        name,
        takes,
        gives,
        refuses,
        says,
        example,
        does: |_, _| Err(Refusal::ForATestAlone),
    }
}

pub const VERBS_OF_TESTS: &[Verb] = &[
    heard_in_a_test(
        ("wait", &[("seconds", Takes::Number)], Gives::Nothing),
        &[Refuses::PlayedNoMore],
        (
            "Lets so many seconds of the game pass, by whole steps of a sixtieth and one at least. The seconds are the game's own and never a clock's, so that a test comes to the same however fast it is run.",
            "press(\"leap\");\nwait(0.5);\nrelease(\"leap\");",
        ),
    ),
    heard_in_a_test(
        (
            "wait_until",
            &[("claim", Takes::Flag), ("at_most", Takes::Number)],
            Gives::Number,
        ),
        &[Refuses::PlayedNoMore],
        (
            "Lets time pass until what is claimed is so, worked out anew before any has passed and after every frame, and gives how many seconds that took. It fails the case where so many seconds pass and it still is not.",
            "let took = wait_until(find(\"scripted\") != (), 2.0);\n\nclaim(took < 1.0);",
        ),
    ),
    heard_in_a_test(
        ("press", ACTION, Gives::Nothing),
        &[Refuses::NoSuchAction, Refuses::AnotherActionThan],
        (
            "Holds the button of an action down, by the action's name and whatever it is bound to, until release. It is heard where a key bound to it would be: not under a menu that has the key.",
            "press(\"leap\");",
        ),
    ),
    heard_in_a_test(
        ("release", ACTION, Gives::Nothing),
        &[Refuses::NoSuchAction, Refuses::AnotherActionThan],
        (
            "Lets go of the button of an action.",
            "press(\"leap\");\nwait(0.2);\nrelease(\"leap\");",
        ),
    ),
    heard_in_a_test(
        ("tap", ACTION, Gives::Nothing),
        &[
            Refuses::NoSuchAction,
            Refuses::AnotherActionThan,
            Refuses::PlayedNoMore,
        ],
        (
            "Presses the button of an action, lets a tenth of a second pass and lets go of it.",
            "tap(\"leap\");",
        ),
    ),
    heard_in_a_test(
        (
            "stick",
            &[
                ("action", Takes::Text),
                ("across", Takes::Number),
                ("forward", Takes::Number),
            ],
            Gives::Nothing,
        ),
        &[Refuses::NoSuchAction, Refuses::AnotherActionThan],
        (
            "Leans the stick of an action that goes two ways or four, each from -1 to 1, and holds it there until it is leant otherwise; with 0 and 0 it is let go. An action of two ways hears across alone.",
            "stick(\"walk\", 0.0, 1.0);\nwait(1.0);\nstick(\"walk\", 0.0, 0.0);",
        ),
    ),
    heard_in_a_test(
        (
            "push",
            &[
                ("action", Takes::Text),
                ("across", Takes::Number),
                ("down", Takes::Number),
            ],
            Gives::Nothing,
        ),
        &[Refuses::NoSuchAction, Refuses::AnotherActionThan],
        (
            "Pushes an action that hears a pointer or a wheel once, by as much as the action would be told: the pointer's units across and down, or the wheel's notches across.",
            "push(\"look\", 120.0, 0.0);",
        ),
    ),
    heard_in_a_test(
        ("click", &[("entity", Takes::Entity)], Gives::Nothing),
        &[
            Refuses::Without,
            Refuses::NotToBePressed,
            Refuses::PlayedNoMore,
        ],
        (
            "Lets a frame pass, puts the pointer over the middle of a button or mark of the interface, presses it and lets go of it, each in a frame of its own, as a person does. It is refused where a pointer could not press it: hidden, off, held by a panel that keeps to itself, under something else, or out of its panel.",
            "let play = make();\n\nplay.panel = #{ wide: 200.0, high: 60.0 };\nplay.button = #{};\nclick(play);",
        ),
    ),
    heard_in_a_test(
        (
            "point",
            &[("across", Takes::Number), ("down", Takes::Number)],
            Gives::Nothing,
        ),
        &[Refuses::PlayedNoMore],
        (
            "Puts the pointer at a place of the screen, in the interface's lengths, 1080 down it, and lets a frame pass. The screen is the one the test says with a variable screen, two whole numbers of pixels, and 1920 by 1080 where it says none.",
            "point(960.0, 540.0);",
        ),
    ),
    heard_in_a_test(
        ("wheel", &[("notches", Takes::Number)], Gives::Nothing),
        &[Refuses::PlayedNoMore],
        (
            "Turns the wheel by so many notches, down where the number is above 0, where the pointer is, and lets a frame pass.",
            "point(960.0, 540.0);\nwheel(2.0);",
        ),
    ),
    heard_in_a_test(
        (
            "drag",
            &[("from", Takes::Entity), ("to", Takes::Entity)],
            Gives::Nothing,
        ),
        &[
            Refuses::Without,
            Refuses::NotToBePressed,
            Refuses::PlayedNoMore,
        ],
        (
            "Presses one thing of the interface, carries the pointer to the middle of another and lets go there, as a person picks a thing up and sets it down.",
            "let thing = make();\n\nthing.panel = #{ wide: 100.0, high: 60.0 };\nthing.button = #{};\nthing.drags = #{ kind: \"thing\" };\nlet place = make();\n\nplace.panel = #{ wide: 100.0, high: 60.0 };\nplace.takes = #{ kinds: \"thing\" };\ndrag(thing, place);",
        ),
    ),
    heard_in_a_test(
        ("write", &[("text", Takes::Text)], Gives::Nothing),
        &[Refuses::NoFieldHasTheKeys, Refuses::PlayedNoMore],
        (
            "Types a text into the field that has the keys, as an input method writes it, and lets a frame pass. A field has them once it has been clicked.",
            "let note = make();\n\nnote.panel = #{ wide: 300.0, high: 60.0 };\nnote.button = #{};\nnote.field = #{};\nclick(note);\nwrite(\"hello\");",
        ),
    ),
    heard_in_a_test(
        ("key", &[("name", Takes::Text)], Gives::Nothing),
        &[Refuses::NoSuchKey, Refuses::PlayedNoMore],
        (
            "Strikes a key by its name, as Enter, Escape, Backspace, ArrowLeft or KeyA, with Shift, Control or Alt before it and a plus between, and lets a frame pass.",
            "key(\"Escape\");\nkey(\"Shift+ArrowLeft\");",
        ),
    ),
    heard_in_a_test(
        ("joins", &[("network", Takes::Text)], Gives::Anything),
        &[
            Refuses::NoSuchNetwork,
            Refuses::NeverGotIn,
            Refuses::TooMany,
            Refuses::PlayedNoMore,
        ],
        (
            "Lets one more join the game the case plays, over a network said as --network takes it, or with joins() over one that loses and delays nothing, and gives a handle for them once they are told the game. Three at most play beside the case's own. Everyone passes time together, the one who hosts first.",
            "asks_for_players(2);\nlet friend = joins(\"poor\");\n\nas_player(friend) {\n    wait(0.2);\n}\nleaves(friend);",
        ),
    ),
    heard_in_a_test(
        ("leaves", &[("who", Takes::Anything)], Gives::Nothing),
        &[Refuses::NoLongerIn, Refuses::PlayedNoMore],
        (
            "Lets one who joined leave the game, as friend.leaves() does too.",
            "let friend = joins(\"none\");\n\nfriend.leaves();",
        ),
    ),
    heard_in_a_test(
        ("as_player", &[("who", Takes::Anything)], Gives::Nothing),
        &[Refuses::NoLongerIn],
        (
            "Runs what follows in braces as the one who joined: the sticks, presses, clicks and tapes are theirs, and find and every part are of the game as their machine has it. An entity found outside is the other machine's, so find it anew inside.",
            "let friend = joins(\"none\");\n\nas_player(friend) {\n    claim(!has_left());\n}",
        ),
    ),
    heard_in_a_test(
        ("plays", &[("tape", Takes::Text)], Gives::Number),
        &[Refuses::NoTape, Refuses::PlayedNoMore],
        (
            "Plays a tape of what was pressed, a file beside the test or in the project, from its beginning to its end, and gives how many seconds it took. What was held before is let go.",
            "try {\n    plays(\"run.tape\");\n} catch {\n    print(\"there is no such tape\");\n}",
        ),
    ),
    heard_in_a_test(
        ("begin_tape", &[("tape", Takes::Text)], Gives::Number),
        &[Refuses::NoTape, Refuses::PlayedNoMore],
        (
            "Begins a tape as plays does, but comes back at once with how many seconds it lasts: what is on it is pressed as the case lets time pass, so that claims can be made at moments of it.",
            "try {\n    begin_tape(\"run.tape\");\n    wait(0.5);\n    claim(!has_left());\n} catch {\n    print(\"there is no such tape\");\n}",
        ),
    ),
    heard_in_a_test(
        ("has_left", &[], Gives::Flag),
        &[],
        (
            "Whether the game was left, as by a button that ends it. No time passes any more once it was.",
            "claim(!has_left());",
        ),
    ),
    heard_in_a_test(
        ("pass_over", &[("why", Takes::Text)], Gives::Nothing),
        &[],
        (
            "Ends the case there, told as passed over with the reason: it neither holds nor fails, and the command does not fail for it. Where a claim has already failed, the failure stands.",
            "if all_with(\"sky\").is_empty() {\n    pass_over(\"there is no sky to look at\");\n}",
        ),
    ),
    heard_in_a_test(
        ("may_last", &[("seconds", Takes::Number)], Gives::Nothing),
        &[Refuses::NoSuchLongest],
        (
            "Says how many seconds of the game this case may last, above 0 and at most 600, counted from its beginning, over what let longest of the file says.",
            "may_last(30.0);\nwait(1.0);",
        ),
    ),
    heard_in_a_test(
        ("begin_chance", &[("number", Takes::Number)], Gives::Nothing),
        &[],
        (
            "Begins the chance of the case's game, of every player in it and of the scenes it goes to, from a number, so that other courses of it can be tried: one number gives one course. What fell before stays as it fell. Unsaid, chance begins as in any game.",
            "begin_chance(7);\n\nlet share = random();",
        ),
    ),
    heard_in_a_test(
        ("claim", &[("holds", Takes::Flag)], Gives::Nothing),
        &[],
        (
            "Fails the case where what is claimed is false, telling the file and the line it stands on.",
            "claim(find(\"scripted\") != ());",
        ),
    ),
    heard_in_a_test(
        (
            "claim_equal",
            &[("found", Takes::Anything), ("wanted", Takes::Anything)],
            Gives::Nothing,
        ),
        &[],
        (
            "Fails the case where the two are not the same, telling both. A whole number is the same as one that is not whole of the same worth.",
            "claim_equal(all_with(\"sky\").len(), 0);",
        ),
    ),
    heard_in_a_test(
        (
            "claim_near",
            &[
                ("found", Takes::Anything),
                ("wanted", Takes::Anything),
                ("within", Takes::Number),
            ],
            Gives::Nothing,
        ),
        &[],
        (
            "Fails the case where two numbers, or two vectors, lie farther apart than given, telling both.",
            "claim_near(vec(0, 1, 0), vec(0, 1.01, 0), 0.1);",
        ),
    ),
];
