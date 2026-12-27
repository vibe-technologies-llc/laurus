module flights;

import shared.chance;
import shared.fog;
import shared.laidover;
import shared.lighting;
import shared.puffs;
import shared.shape;
import shared.viewed;
import shared.wafting;
import shared.world;

public static const uint BOUNCES = 1;
public static const uint SLIDES = 2;
public static const uint STAYS = 3;
public static const uint GOES = 4;

public static const uint FLIES = 0;
public static const uint SLID = 1;
public static const uint RESTS = 2;
public static const uint GONE = 3;
static const uint WHAT_IT_DOES = 7;
static const uint IS_HELD = 8;
static const uint FACES_THE_OTHER_WAY = 16;
static const uint STRIKES_FROM = 8;

public static const float STRUCK_NOTHING_YET = -1.0;
public static const float CARRIED_AT_MOST = 8.0;
static const float FADES_OVER_THE_LAST = 2.0;
static const float LEAST_REACH = 1e-3;
static const float REACHES_MORE_A_METRE = 2e-5;
static const float SLANTS_HEEDED_TO = 0.25;
static const float LEAST_WAY = 1e-6;
static const float SOLID_FROM = 0.5;
static const float FARTHEST_INSIDE = 1000.0;
static const float LIFTED_OFF = 2e-3;
static const float ROUNDS_A_CORNER = 0.02;
static const float LEAVES_FASTER_THAN = 0.05;
static const float TOO_SLOW_TO_BOUNCE = 0.01;
static const float STEPS_TOO_SHORT_TO_BOUNCE = 2.0;
static const float SPREADS_BY_CHANCE = 0.15;
static const float PRESSED_BACK_AT = 0.5;
static const uint MOST_STRIKES_A_STRETCH = 4;
static const uint MOST_CROSSED = 6;
static const float SHARE_PAST_WHAT_IS_LEFT = 0.1;

public struct Meeting
{
    public uint emitter;
    public uint does;
    public float keepsAlong;
    public float keepsAgainst;
    public float solid;
    public uint mostStrikes;
    public float latest;
    public float step;
    public uint steps;
    public uint stride;
    public uint firstFlight;
    public uint flights;
    public uint firstFlightBefore;
    public uint flightsBefore;
    public int birthsSince;
    public float splashLasts;
    public float3 anchor;
    public float3 anchorWent;
    public float3 centre;
    public float reach;
};

public struct Flight
{
    public float3 at;
    public float launchedAt;
    public float3 velocity;
    public uint doing;
    public float3 shown;
    public float struckAt;
    public float3 struckPlace;
    public float struckAgo;
    public uint struckFacing;
    public uint facing;
    public uint heldBy;
    public uint heldThing;
    public uint heldIndices;
    public uint heldTriangle;
    public float2 heldBetween;

    public uint does()
    {
        return doing & WHAT_IT_DOES;
    }

    public uint strikes()
    {
        return doing >> STRIKES_FROM;
    }

    public bool goesOn()
    {
        return does() == FLIES || does() == SLID;
    }

    public bool isUnstruck()
    {
        return launchedAt <= 0.0 && doing < (1u << STRIKES_FROM);
    }

    [mutating]
    public void now(uint what)
    {
        doing = (doing & ~(WHAT_IT_DOES | IS_HELD | FACES_THE_OTHER_WAY)) | what;
    }
};

public struct Thrown
{
    public Emitted emitter;
    public Meeting meeting;
    public Born born;
    public float life;
    public float speed;
    public float smaller;
    public float spin;

    public float ageAt(float ago)
    {
        return born.ago - ago;
    }

    float reachAt(float ago, float3 place)
    {
        float half = momentAt(emitter, saturate(ageAt(ago) / life)).half * smaller * meeting.solid;

        return max(half, LEAST_REACH + length(place) * REACHES_MORE_A_METRE);
    }

    public Born launched(Flight flight)
    {
        Born from = born;

        if (flight.isUnstruck())
        {
            from.along *= speed;

            return from;
        }

        from.at = flight.at + meeting.anchor;
        from.ago = born.ago - flight.launchedAt;
        from.along = flight.velocity;

        return blownFrom(emitter, from);
    }
};

struct Air
{
    float3 blown;
    float3 lagging;
};

struct Wall
{
    bool anything;
    float far;
    float3 facing;
    uint slot;
    uint triangle;
    float2 between;
    bool facesTheOtherWay;
};

uint packedFacing(float3 facing)
{
    int2 steps = int2(round(folded(facing) * 32767.0));

    return (uint(steps.x) & 0xffff) | (uint(steps.y) << 16);
}

public float3 unpackedFacing(uint packed)
{
    int2 steps = int2(int(packed << 16) >> 16, int(packed) >> 16);

    return unfolded(float2(steps) / 32767.0);
}

Air airAt(Emitted emitter, float ago)
{
    uint first = emitter.firstKnot;
    uint last = emitter.firstKnot + emitter.knots - 1;

    for (uint halved = 0; halved < 8 && last - first > 1; halved++)
    {
        uint middle = (first + last) / 2;

        if (knots[middle].ago > ago)
        {
            first = middle;
        }
        else
        {
            last = middle;
        }
    }

    Knot before = knots[first];
    Knot after = knots[last];
    float between = before.ago - after.ago;
    float share = between > 0.0 ? saturate((before.ago - ago) / between) : 1.0;
    Air air;

    air.blown = lerp(before.blown, after.blown, share);
    air.lagging = lerp(before.lagging, after.lagging, share);

    return air;
}

float3 placeAsOf(Emitted emitter, Born from, float life, float ago, bool isBefore)
{
    float age = max(from.ago - ago, 0.0);
    Slowed slowed = Slowed.by(emitter.drag, age);
    float3 place = from.at + from.along * slowed.gone + emitter.falls * slowed.fallen;

    if (emitter.drag > DRAG_THE_WIND_NEEDS)
    {
        Air air = airAt(emitter, ago);

        place += (from.blown - air.blown) - (air.lagging - from.lagging * slowed.left);
    }

    if (emitter.swirls > 0.0)
    {
        float swirled = emitter.swirled - ago / emitter.life;
        place += stirredAt(emitter, place, swirled, isBefore) * (emitter.swirls * age / life);
    }

    return place;
}

public float3 placeOf(Emitted emitter, Born from, float life, float ago)
{
    return placeAsOf(emitter, from, life, ago, false);
}

public float3 velocityOf(Emitted emitter, Born from, float ago)
{
    Slowed slowed = Slowed.by(emitter.drag, max(from.ago - ago, 0.0));
    float3 velocity = from.along * slowed.left + emitter.falls * slowed.gone;

    if (emitter.drag > DRAG_THE_WIND_NEEDS)
    {
        velocity += (airAt(emitter, ago).lagging - from.lagging * slowed.left) * emitter.drag;
    }

    return velocity;
}

struct Crossed
{
    bool anything;
    bool isFromBehind;
    float far;
    uint slot;
    uint triangle;
    float2 between;
};

Crossed nearestAlong(float3 from, float3 along, float nearest, float far)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Crossed found;

    ray.Origin = from;
    ray.Direction = along;
    ray.TMin = nearest;
    ray.TMax = far;

    query.TraceRayInline(traced, RAY_FLAG_NONE, NOT_CUT, ray);

    while (query.Proceed())
    {
        if (query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE
            && !isPassedBy(
                query.CandidateInstanceID(),
                query.CandidatePrimitiveIndex(),
                query.CandidateTriangleBarycentrics(),
                0.0,
                SOLID_FROM))
        {
            query.CommitNonOpaqueTriangleHit();
        }
    }

    found.anything = query.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
    found.isFromBehind = !query.CommittedTriangleFrontFace();
    found.far = query.CommittedRayT();
    found.slot = query.CommittedInstanceID();
    found.triangle = query.CommittedPrimitiveIndex();
    found.between = query.CommittedTriangleBarycentrics();

    return found;
}

bool isClosedBehind(float3 from, float3 along)
{
    Crossed behind = nearestAlong(from, -along, 0.0, FARTHEST_INSIDE);

    return behind.anything && behind.isFromBehind;
}

bool isLeftFromBehind(uint slot)
{
    return (materials[instances[slot].material].flags & (GROUND | WAVES | SOLID)) != 0;
}

float3 placeInATriangle(Instance instance, uint triangle, float2 between, out float3 facing)
{
    uint3 corners = cornersOf(instance, triangle);
    float3 a = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.x));
    float3 b = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.y));
    float3 c = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.z));
    float3 spanned = cross(b - a, c - a);

    facing = dot(spanned, spanned) > 0.0 ? normalize(spanned) : float3(0.0, 1.0, 0.0);

    return a * (1.0 - between.x - between.y) + b * between.x + c * between.y;
}

Wall metAlong(float3 from, float3 along, float far)
{
    float nearest = 0.0;
    Wall met;

    met.anything = false;

    for (uint crossed = 0; crossed < MOST_CROSSED; crossed++)
    {
        Crossed found = nearestAlong(from, along, nearest, far);

        if (!found.anything)
        {
            return met;
        }

        if (found.isFromBehind && (isLeftFromBehind(found.slot) || isClosedBehind(from, along)))
        {
            nearest = found.far + (LEAST_REACH + length(from) * REACHES_MORE_A_METRE) * SHARE_PAST_WHAT_IS_LEFT;

            continue;
        }

        placeInATriangle(instances[found.slot], found.triangle, found.between, met.facing);
        met.anything = true;
        met.far = found.far;
        met.slot = found.slot;
        met.triangle = found.triangle;
        met.between = found.between;
        met.facesTheOtherWay = dot(met.facing, along) > 0.0;
        met.facing = met.facesTheOtherWay ? -met.facing : met.facing;

        return met;
    }

    return met;
}

public Flight begun(Thrown thrown)
{
    Flight flight = {};

    flight.at = thrown.born.at - thrown.meeting.anchor;
    flight.velocity = thrown.born.along * thrown.speed;
    flight.struckAt = STRUCK_NOTHING_YET;
    flight.struckAgo = STRUCK_NOTHING_YET;

    return flight;
}

public float3 turnedOutward(float3 facing, float3 upward)
{
    return turnedTo(facing, float3(upward.x, -upward.z, upward.y));
}

float3 turnedAlong(Thrown thrown, float3 velocity, float3 facing, uint strikes)
{
    Chance chance = Chance.of(
        uint2(asuint(thrown.born.turned), thrown.emitter.seed),
        strikes,
        15);
    float around = chance.one() * 2.0 * PI;
    float speed = length(velocity);
    float3 aside = turnedTo(facing, float3(cos(around), sin(around), 0.0)) * (speed * SPREADS_BY_CHANCE);
    float3 along = velocity - facing * dot(velocity, facing) + aside;

    return along * (speed / max(length(along), 1e-6));
}

void laidOn(inout Flight flight, Wall met, float3 touches, float3 anchor)
{
    Instance instance = instances[met.slot];

    flight.now(RESTS);
    flight.at = touches - anchor;
    flight.velocity = 0.0;

    if (instance.thing != NO_THING && (materials[instance.material].flags & WAVES) == 0)
    {
        flight.doing |= IS_HELD | (met.facesTheOtherWay ? FACES_THE_OTHER_WAY : 0);
        flight.heldBy = met.slot;
        flight.heldThing = instance.thing;
        flight.heldIndices = instance.indices;
        flight.heldTriangle = met.triangle;
        flight.heldBetween = met.between;
    }
}

void struckBy(Thrown thrown, inout Flight flight, Wall met, float3 place, float3 touches, float3 velocity, float ago)
{
    Meeting meeting = thrown.meeting;
    float age = thrown.ageAt(ago);
    float against = min(dot(velocity, met.facing), 0.0);
    float3 along = velocity - met.facing * dot(velocity, met.facing);
    bool wasSliding = flight.does() == SLID;

    flight.at = place - meeting.anchor;
    flight.launchedAt = max(age, 1e-6);
    flight.facing = packedFacing(met.facing);

    if (wasSliding)
    {
        flight.velocity = velocity - met.facing * against;

        return;
    }

    if (flight.struckAt < 0.0 || age - flight.struckAt >= meeting.splashLasts || meeting.does == STAYS)
    {
        flight.struckAt = age;
        flight.struckPlace = touches - meeting.anchor;
        flight.struckFacing = packedFacing(met.facing);
    }

    flight.doing += 1u << STRIKES_FROM;

    if (meeting.does == GOES || (meeting.mostStrikes > 0 && flight.strikes() >= meeting.mostStrikes && meeting.does != STAYS))
    {
        flight.now(GONE);

        return;
    }

    if (meeting.does == STAYS)
    {
        laidOn(flight, met, touches, meeting.anchor);

        return;
    }

    float pressed = max(-dot(thrown.emitter.falls, met.facing), 0.0) * meeting.step;
    float springs = -against * meeting.keepsAgainst;

    if (meeting.does == SLIDES)
    {
        flight.now(SLID);
        flight.velocity = turnedAlong(thrown, velocity, met.facing, flight.strikes()) * meeting.keepsAlong;
    }
    else if (springs <= pressed * STEPS_TOO_SHORT_TO_BOUNCE + TOO_SLOW_TO_BOUNCE)
    {
        flight.now(SLID);
        flight.velocity = along * meeting.keepsAlong;
    }
    else
    {
        flight.velocity = along * meeting.keepsAlong + met.facing * springs;
    }
}

void slidOn(Thrown thrown, inout Flight flight, float3 place, float3 velocity, float way, float passed, float until)
{
    Meeting meeting = thrown.meeting;
    float3 facing = unpackedFacing(flight.facing);
    float reach = thrown.reachAt(until, place);
    float margin = max(ROUNDS_A_CORNER, max(reach, way) * 0.5);
    Wall met = metAlong(place, -facing, reach + margin);

    flight.velocity = velocity - facing * min(dot(velocity, facing), 0.0);

    if (met.anything)
    {
        place += -facing * met.far + met.facing * reach;
        flight.facing = packedFacing(met.facing);
        flight.velocity -= met.facing * min(dot(flight.velocity, met.facing), 0.0);
    }

    if (!met.anything || dot(flight.velocity, met.facing) > LEAVES_FASTER_THAN)
    {
        flight.now(FLIES);
    }
    else
    {
        flight.velocity *= pow(max(meeting.keepsAlong, 1e-6), passed);
    }

    flight.at = place - meeting.anchor;
    flight.launchedAt = max(thrown.ageAt(until), 1e-6);
}

public void stretched(Thrown thrown, inout Flight flight, float ago, float until)
{
    Emitted emitter = thrown.emitter;
    float slidFrom = ago;
    float3 stoodAt = 0.0;

    for (uint turn = 0; turn < MOST_STRIKES_A_STRETCH; turn++)
    {
        Born from = thrown.launched(flight);
        float3 start = placeOf(emitter, from, thrown.life, ago);
        float3 end = placeOf(emitter, from, thrown.life, until);
        bool isSliding = flight.does() == SLID;

        if (isSliding)
        {
            float3 facing = unpackedFacing(flight.facing);

            end -= facing * min(dot(end - start, facing), 0.0);
        }

        float3 way = end - start;
        float far = length(way);
        float3 along = far > LEAST_WAY ? way / far : float3(0.0, 1.0, 0.0);
        float reach = thrown.reachAt(until, start);
        Wall met;

        met.anything = false;

        if (far > LEAST_WAY)
        {
            met = metAlong(start, along, far + reach / SLANTS_HEEDED_TO);
        }

        float cosine = met.anything ? max(-dot(met.facing, along), SLANTS_HEEDED_TO) : 1.0;
        float strikesAt = met.anything ? max(met.far - reach / cosine, 0.0) : WITHOUT_END;

        if (strikesAt > far)
        {
            if (isSliding)
            {
                slidOn(
                    thrown,
                    flight,
                    end,
                    velocityOf(emitter, from, until),
                    far,
                    slidFrom - until,
                    until);
            }

            return;
        }

        float when = lerp(ago, until, saturate(strikesAt / far));
        float3 touches = start + along * met.far;
        float3 place = start + along * strikesAt;

        place += met.facing * max(reach - dot(place - touches, met.facing), 0.0);
        struckBy(thrown, flight, met, place, touches, velocityOf(emitter, from, when), when);
        stoodAt = place;

        if (!flight.goesOn())
        {
            return;
        }

        slidFrom = isSliding ? slidFrom : when;
        ago = when;
    }

    flight.at = stoodAt - thrown.meeting.anchor;
    flight.launchedAt = max(thrown.ageAt(until), 1e-6);
}

public float3 restingPlace(Thrown thrown, inout Flight flight, float ago, out float3 facing)
{
    float3 anchor = thrown.meeting.anchor;

    facing = unpackedFacing(flight.facing);

    if ((flight.doing & IS_HELD) == 0)
    {
        return flight.at + anchor;
    }

    uint count;
    uint bytes;

    instances.GetDimensions(count, bytes);

    if (flight.heldBy < count)
    {
        Instance instance = instances[flight.heldBy];

        if (instance.thing == flight.heldThing && instance.indices == flight.heldIndices)
        {
            float3 place = placeInATriangle(instance, flight.heldTriangle, flight.heldBetween, facing);

            facing = (flight.doing & FACES_THE_OTHER_WAY) != 0 ? -facing : facing;
            flight.facing = packedFacing(facing);
            flight.at = place - anchor;

            return place;
        }
    }

    float3 place = flight.at + anchor + facing * thrown.reachAt(ago, flight.at + anchor);

    flight.now(FLIES);
    flight.at = place - anchor;
    flight.launchedAt = max(thrown.ageAt(ago), 1e-6);
    flight.velocity = -facing * PRESSED_BACK_AT;

    return place;
}

public struct Shown
{
    public float3 place;
    public float3 placeBefore;
    public float3 streak;
    public float age;
    public float turnedAt;
    public float left;
    public bool lies;
};

public Born blownFrom(Emitted emitter, Born from)
{
    Air air = airAt(emitter, from.ago);

    from.blown = air.blown;
    from.lagging = air.lagging;

    return from;
}

public Shown shownFlying(Emitted emitter, Born from, float life)
{
    Shown shown = {};

    shown.place = placeOf(emitter, from, life, 0.0);
    shown.placeBefore = placeAsOf(emitter, carriedBack(emitter, from), life, min(emitter.since, from.ago), true);
    shown.streak = emitter.streaks > 0.0
        ? shown.place - placeOf(emitter, from, life, min(emitter.streaks, from.ago))
        : float3(0.0);
    shown.age = from.ago;
    shown.turnedAt = from.ago;
    shown.left = 1.0;

    return shown;
}

public Shown shownOf(Thrown thrown, inout Flight flight)
{
    Emitted emitter = thrown.emitter;
    Shown shown = {};

    if (flight.does() == RESTS)
    {
        float3 facing;
        float3 place = restingPlace(thrown, flight, 0.0, facing);
        float carried = distance(place - thrown.meeting.anchor, flight.struckPlace);

        shown.place = place + facing * (LIFTED_OFF + length(place) * REACHES_MORE_A_METRE * 4.0);
        shown.placeBefore = shown.place;
        shown.streak = facing;
        shown.age = thrown.born.ago;
        shown.turnedAt = flight.struckAt;
        shown.left = saturate((CARRIED_AT_MOST - carried) / FADES_OVER_THE_LAST);
        shown.lies = true;

        return shown;
    }

    shown = shownFlying(emitter, thrown.launched(flight), thrown.life);
    shown.age = thrown.born.ago;
    shown.turnedAt = shown.age;

    if (flight.does() == SLID)
    {
        shown.streak = flight.velocity * emitter.streaks;
    }

    return shown;
}

public uint puffFrom(Emitted emitter, uint which, uint number, Shown shown, float life, float smaller, float turned, float nearest)
{
    float share = shown.age / life;
    Moment moment = momentAt(emitter, share);
    Puff puff = {};

    puff.emitter = which | (shown.lies ? LIES : 0);
    puff.place = shown.place;
    puff.placeBefore = shown.placeBefore + frame.movedBy;
    puff.half = moment.half * smaller;
    puff.opacity = moment.opacity * shown.left;
    puff.colour = moment.colour;
    puff.glow = moment.glow;
    puff.share = share;
    puff.turned = turned;
    puff.streak = shown.streak;

    bool isSeen = puff.opacity > 0.0
        && puff.half > 0.0
        && isInView(puff.place, puff.half * CORNERS_ARE_FARTHER_BY + length(puff.streak), nearest);

    puff.opacity = isSeen ? puff.opacity : 0.0;
    puffs[number] = puff;

    return isSeen ? inLine(dot(puff.place, frame.forward), number) : DEAD;
}
