use glam::{Affine3A, Quat, Vec3};
use toml::{Table, Value};

use super::{Midway, Played, numbers};
use crate::motion::{
    Way,
    inertia::{Inertia, Posed},
    lying::Rising,
};

fn played(state: &str, share: f32) -> Played {
    Played {
        clip: "arm".to_owned(),
        state: state.to_owned(),
        seconds: 0.371_234_5,
        pace: -1.25,
        loops: true,
        share,
        fades_over: 0.3,
        point: Some([1.0 / 3.0, -2.5]),
        chosen: (state == "rises").then(|| "stroll".to_owned()),
    }
}

fn under_way() -> Midway {
    let posed = |place: Vec3, turn: Quat, weights: [f32; 3]| Posed {
        joints: vec![(place, turn), (Vec3::ZERO, Quat::IDENTITY)],
        weights: weights.to_vec(),
    };

    let was = posed(
        Vec3::new(1.0, 2.0, 0.0),
        Quat::from_rotation_z(1.0),
        [0.8, 0.1, 0.5],
    );
    let before = posed(
        Vec3::new(0.9, 2.0, 0.0),
        Quat::from_rotation_z(0.9),
        [0.9, 0.0, 0.5],
    );
    let is = posed(
        Vec3::new(-1.0, 0.0, 0.5),
        Quat::from_rotation_x(0.5),
        [0.2, 0.7, 0.5],
    );

    let mut inertia = Inertia::between(&was, &before, &is, 0.1, 0.3).expect("an offset");

    inertia.goes_on(0.07);

    Midway {
        played: vec![played("rests", 1.0), played("rises", 0.4)],
        since: 0.07,
        inertia: Some(inertia),
        switch: Some(Way {
            of: "arm".to_owned(),
            from: "rests".to_owned(),
            to: "rises".to_owned(),
            fades: true,
            over: 0.3,
            ..Way::default()
        }),
        rising: Some(Rising {
            from: vec![
                Affine3A::from_rotation_translation(
                    Quat::from_rotation_x(1.0 / 3.0),
                    Vec3::new(0.1, 0.2, -0.3),
                ),
                Affine3A::from_scale(Vec3::splat(0.7)),
            ],
            seconds: 0.123_456_7,
            over: 0.6,
        }),
    }
}

fn through_text(midway: &Midway) -> Value {
    let table = Table::from_iter([("arm".to_owned(), midway.written())]);
    let text = table.to_string();

    let read: Table = text.parse().expect("a table");

    read["arm"].clone()
}

fn with(midway: &Midway, change: impl FnOnce(&mut Table)) -> Value {
    let mut written = midway.written();

    change(written.as_table_mut().expect("a table"));
    written
}

fn first_played(table: &mut Table) -> &mut Table {
    table["played"].as_array_mut().expect("a list")[0]
        .as_table_mut()
        .expect("a table")
}

#[test]
fn what_is_under_way_is_written_and_read_back_to_the_bit() {
    let midway = under_way();

    let read = Midway::read(&through_text(&midway)).expect("it is read");

    assert_eq!(read, midway);
    assert_eq!(
        read.inertia.as_ref().map(Inertia::nudges),
        midway.inertia.as_ref().map(Inertia::nudges)
    );
}

#[test]
fn a_rise_is_read_with_no_clip_playing_and_left_out_where_it_is_broken() {
    let midway = under_way();

    let alone = with(&midway, |table| {
        table.insert("played".to_owned(), Value::Array(Vec::new()));
    });
    let broken = [
        ("seconds", Value::Float(0.7)),
        ("seconds", Value::Float(f64::NAN)),
        ("over", Value::Float(0.0)),
        ("over", Value::Float(1e9)),
        ("from", Value::Array(Vec::new())),
        ("from", Value::Array(vec![numbers(&[1.0; 11])])),
        ("from", Value::Array(vec![numbers(&[1.0; 12])])),
        ("from", Value::Array(vec![numbers(&[0.0; 12])])),
    ]
    .map(|(key, value)| {
        with(&midway, |table| {
            table["rising"]
                .as_table_mut()
                .expect("a table")
                .insert(key.to_owned(), value);
        })
    });

    assert_eq!(
        Midway::read(&alone).expect("it is read").rising,
        midway.rising
    );

    for broken in &broken {
        assert_eq!(
            Midway::read(broken).expect("it is read").rising,
            None,
            "{broken}"
        );
    }
}

#[test]
fn what_is_under_way_and_broken_is_not_read() {
    let midway = under_way();

    let broken = [
        with(&midway, |table| {
            first_played(table).insert("seconds".to_owned(), Value::Float(f64::NAN));
        }),
        with(&midway, |table| {
            first_played(table).insert("share".to_owned(), Value::Float(1.5));
        }),
        with(&midway, |table| {
            first_played(table).insert("pace".to_owned(), Value::Float(f64::INFINITY));
        }),
        with(&midway, |table| {
            first_played(table).insert(
                "point".to_owned(),
                Value::Array(vec![Value::Float(1.0), Value::Float(f64::NAN)]),
            );
        }),
        with(&midway, |table| {
            first_played(table).insert("clip".to_owned(), Value::String("a".repeat(2000)));
        }),
        with(&midway, |table| {
            let played = table["played"].as_array().expect("a list").clone();

            table.insert(
                "played".to_owned(),
                Value::Array(played.iter().cycle().take(5).cloned().collect()),
            );
        }),
        with(&midway, |table| {
            table.insert("played".to_owned(), Value::Array(Vec::new()));
            table.remove("rising");
        }),
        with(&midway, |table| {
            table.insert("since".to_owned(), Value::Float(f64::NEG_INFINITY));
        }),
        with(&midway, |table| {
            table.insert("switch".to_owned(), Value::Integer(3));
        }),
        Value::Integer(1),
    ];

    for broken in broken {
        assert_eq!(Midway::read(&broken), None, "{broken}");
    }
}

#[test]
fn an_easing_that_is_broken_or_too_long_is_dropped_and_what_else_is_under_way_kept() {
    let midway = under_way();

    let unread = |change: fn(&mut Table)| {
        let written = with(&midway, |table| {
            change(table["inertia"].as_table_mut().expect("a table"));
        });

        Midway::read(&written).expect("it is read")
    };

    let broken = [
        unread(|inertia| {
            inertia["joints"].as_array_mut().expect("a list")[0] =
                Value::Array(vec![Value::Float(f64::NAN); 12]);
        }),
        unread(|inertia| {
            inertia["joints"].as_array_mut().expect("a list")[0] =
                Value::Array(vec![Value::Float(1.0); 5]);
        }),
        unread(|inertia| {
            inertia.insert(
                "joints".to_owned(),
                Value::Array(vec![Value::Array(Vec::new()); 5000]),
            );
        }),
        unread(|inertia| {
            inertia.insert("since".to_owned(), Value::Float(f64::NAN));
        }),
        unread(|inertia| {
            inertia["weights"].as_array_mut().expect("a list")[0] =
                Value::Array(vec![Value::Float(f64::INFINITY); 3]);
        }),
        unread(|inertia| {
            inertia.insert("weights".to_owned(), Value::Boolean(true));
        }),
    ];

    for read in broken {
        assert_eq!(read.inertia, None);
        assert_eq!(read.played, midway.played);
    }
}

#[test]
fn an_easing_read_from_numbers_past_what_one_could_be_stays_finite() {
    let far = Value::Array(
        [
            1.0, 0.0, 0.0, 1e30, -1e30, 1e30, 3.0, 0.0, 0.0, 1e30, -5.0, 1e30,
        ]
        .map(Value::Float)
        .to_vec(),
    );
    let written = with(&under_way(), |table| {
        table["inertia"]["joints"].as_array_mut().expect("a list")[0] = far;
        table["inertia"]["weights"].as_array_mut().expect("a list")[0] =
            Value::Array([-1e30, 1e30, 1e30].map(Value::Float).to_vec());
        table["inertia"]["since"] = Value::Float(0.01);
    });

    let read = Midway::read(&written).expect("it is read");
    let inertia = read.inertia.expect("an easing");

    let nudges = inertia.nudges();

    assert!(
        nudges.weights.iter().all(|weight| weight.is_finite()),
        "{nudges:?}"
    );

    for nudge in nudges.joints {
        assert!(
            nudge.place.is_finite() && nudge.turn.is_finite(),
            "{nudge:?}"
        );
        assert!(nudge.turn.is_normalized(), "{nudge:?}");
    }
}

#[test]
fn an_easing_saved_before_models_had_morphs_eases_the_joints_alone() {
    let midway = under_way();

    let written = with(&midway, |table| {
        table["inertia"]
            .as_table_mut()
            .expect("a table")
            .remove("weights");
    });
    let read = Midway::read(&written).expect("it is read");

    let [was, is] = [&midway, &read].map(|midway| {
        midway
            .inertia
            .as_ref()
            .map(Inertia::nudges)
            .expect("an easing")
    });

    assert_eq!(is.joints, was.joints);
    assert!(is.weights.is_empty(), "{is:?}");
}
