let pace = 2.5;
let middle = vec(20.0, 0.0, 4.0);
let top = 2.4;
let edge = 1.8;
let side = 1.0;
let waited = 0.0;

fn each_step(seconds) {
    let at = me.place.at;
    let along = (at.x - middle.x) * side;
    let over = vec(side * pace, 0.0, 0.0);
    let wish = vec(0.0, 0.0, 0.0);

    if rope_held_by(me) != () {
        let goes = velocity(me).x * side;

        if at.y < top + 0.2 && abs(along) < 1.0 {
            wish = vec(0.0, pace, 0.0);
        } else if along > edge - 0.5 && goes > 0.3 && goes < 3.0 {
            leap(me, 0.4);
            wish = over;
        } else {
            wish = if goes >= 0.0 { over } else { -over };
        }
    } else if doing(me) == "in the air" {
        wish = over;
    } else if at.y < top - 0.1 {
        wish = toward_there(at, middle, pace);

        if wish.length() == 0.0 {
            wish = vec(0.0, pace, 0.0);
        }
    } else if along < 0.0 {
        wish = over;
        waited = 0.0;

        if along > -edge - 0.2 {
            leap(me, 0.5);
        }
    } else if along < edge + 2.0 {
        wish = toward_there(at, middle + vec(side * (edge + 2.4), 0.0, 0.0), pace);
    } else {
        waited += seconds;

        if waited > 2.0 {
            side = -side;
        }
    }

    walk(me, wish);

    if rope_held_by(me) == () && wish.length() > 0.1 {
        me.place.bearing = atan(wish.x, -wish.z).to_degrees();
    }
}

fn toward_there(from, to, pace) {
    let left = vec(to.x - from.x, 0.0, to.z - from.z);

    if left.length() < 0.05 {
        return vec(0.0, 0.0, 0.0);
    }

    left / left.length() * min(pace, left.length() * 4.0)
}
