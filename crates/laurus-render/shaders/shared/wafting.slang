module wafting;

import shared.chance;
import shared.puffs;
import shared.shape;
import shared.viewed;

static const uint MOST_KNOTS_HALVED = 8;
static const float HARDLY_DRAGGED = 1e-2;
public static const float DRAG_THE_WIND_NEEDS = 1e-2;
public static const float SMALLER_BY = 0.5;
static const int KNOTS_OF_A_SWIRL = 64;
public static const float CORNERS_ARE_FARTHER_BY = sqrt(2.0);

[[vk::binding(20, 0)]] public StructuredBuffer<Emitted> emitters;
[[vk::binding(21, 0)]] public RWStructuredBuffer<Puff> puffs;
[[vk::binding(22, 0)]] public RWStructuredBuffer<uint> line;
[[vk::binding(23, 0)]] public StructuredBuffer<Knot> knots;

public struct Born
{
    public float3 at;
    public float ago;
    public float3 along;
    public float3 blown;
    public float3 lagging;
    public float turned;
};

public struct Slowed
{
    public float left;
    public float gone;
    public float fallen;

    public static Slowed by(float drag, float age)
    {
        float folds = drag * age;
        Slowed slowed;

        slowed.left = exp(-folds);

        if (folds < HARDLY_DRAGGED)
        {
            slowed.gone = age * (1.0 - folds * (0.5 - folds / 6.0));
            slowed.fallen = age * age * (0.5 - folds * (1.0 / 6.0 - folds / 24.0));
        }
        else
        {
            slowed.gone = (1.0 - slowed.left) / drag;
            slowed.fallen = (age - slowed.gone) / drag;
        }

        return slowed;
    }
};

public float3 turnedBy(float4 turn, float3 along)
{
    float3 half = cross(turn.xyz, along) * 2.0;

    return along + half * turn.w + cross(turn.xyz, half);
}

public float3 turnedBackBy(float4 turn, float3 along)
{
    return turnedBy(float4(-turn.xyz, turn.w), along);
}

public Born carriedBack(Emitted emitter, Born born)
{
    if (emitter.carried == 0)
    {
        return born;
    }

    born.at = emitter.stoodBefore
        + turnedBy(emitter.turnedBefore, turnedBackBy(emitter.turned, born.at - emitter.stood));
    born.along = turnedBy(emitter.turnedBefore, turnedBackBy(emitter.turned, born.along));

    return born;
}

public float3 anywhereIn(Emitted emitter, inout Chance chance)
{
    float2 two = chance.two();
    float one = chance.one();

    if (emitter.isABox != 0)
    {
        return (float3(two, one) * 2.0 - 1.0) * emitter.half;
    }

    float height = two.x * 2.0 - 1.0;
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = 2.0 * PI * two.y;

    return float3(out * cos(around), height, out * sin(around)) * (pow(one, 1.0 / 3.0) * emitter.half);
}

public float3 alongItsSpread(Emitted emitter, inout Chance chance)
{
    float2 two = chance.two();
    float height = lerp(1.0, emitter.cosineOfTheSpread, two.x);
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = 2.0 * PI * two.y;

    return float3(out * cos(around), height, out * sin(around));
}

public struct Passed
{
    public float3 at;
    public float ago;
    public float4 turned;
    public float3 blown;
    public float3 lagging;
};

public Passed passedAt(Emitted emitter, uint birth)
{
    uint first = emitter.firstKnot;
    uint last = emitter.firstKnot + emitter.knots - 1;
    float wanted = float(birth + 1);

    for (uint halved = 0; halved < MOST_KNOTS_HALVED && last - first > 1; halved++)
    {
        uint middle = (first + last) / 2;

        if (knots[middle].births < wanted)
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
    float between = after.births - before.births;
    float share = between > 0.0 ? saturate((wanted - before.births) / between) : 1.0;
    Passed passed;

    passed.turned = normalize(lerp(before.turned, after.turned, share));
    passed.at = lerp(before.at, after.at, share);
    passed.ago = lerp(before.ago, after.ago, share);
    passed.blown = lerp(before.blown, after.blown, share);
    passed.lagging = lerp(before.lagging, after.lagging, share);

    return passed;
}

public Born born(Emitted emitter, uint birth, inout Chance chance)
{
    Passed passed = passedAt(emitter, birth);
    Born born;

    born.at = passed.at + turnedBy(passed.turned, anywhereIn(emitter, chance));
    born.along = turnedBy(passed.turned, alongItsSpread(emitter, chance));
    born.ago = passed.ago;
    born.blown = passed.blown;
    born.lagging = passed.lagging;
    born.turned = chance.one() * 2.0 * PI;

    return born;
}

uint3 mixed(uint3 at)
{
    at = at * 1664525u + 1013904223u;
    at.x += at.y * at.z;
    at.y += at.z * at.x;
    at.z += at.x * at.y;
    at ^= at >> 16;
    at.x += at.y * at.z;
    at.y += at.z * at.x;
    at.z += at.x * at.y;

    return at;
}

float3 swirlAt(int3 knot)
{
    return float3(mixed(uint3(knot & (KNOTS_OF_A_SWIRL - 1))) >> 8) / 8388608.0 - 1.0;
}

public float3 swirlAbout(float3 at)
{
    int3 corner = int3(floor(at));
    float3 part = at - floor(at);
    float3 found = 0.0;

    part = part * part * (3.0 - 2.0 * part);

    for (int tap = 0; tap < 8; tap++)
    {
        int3 aside = int3(tap & 1, (tap >> 1) & 1, tap >> 2);
        float3 near = lerp(1.0 - part, part, float3(aside));

        found += swirlAt(corner + aside) * (near.x * near.y * near.z);
    }

    return found;
}

public float3 stirredAt(Emitted emitter, float3 place, float swirled, bool isBefore)
{
    if (emitter.carried == 0)
    {
        float3 at = place * emitter.swirlsPerMetre + emitter.swirlsFrom - float3(0.0, swirled, 0.0);

        return swirlAbout(at);
    }

    float3 stood = isBefore ? emitter.stoodBefore : emitter.stood;
    float4 turned = isBefore ? emitter.turnedBefore : emitter.turned;
    float3 own = turnedBackBy(turned, place - stood) * emitter.swirlsPerMetre;

    return turnedBy(turned, swirlAbout(own - float3(0.0, swirled, 0.0)));
}

public float3 placeAt(Emitted emitter, Born born, float speed, float life, float age, float ago, bool isBefore)
{
    Slowed slowed = Slowed.by(emitter.drag, age);
    float3 place = born.at + born.along * (speed * slowed.gone) + emitter.falls * slowed.fallen;

    if (emitter.drag > DRAG_THE_WIND_NEEDS)
    {
        float share = emitter.since > 0.0 ? saturate(ago / emitter.since) : 0.0;
        float3 blown = born.blown - emitter.blownSince * share;
        float3 lagging = lerp(emitter.laggingNow, emitter.laggingBefore, share);

        place += blown - (lagging - born.lagging * slowed.left);
    }

    if (emitter.swirls > 0.0)
    {
        float swirled = isBefore ? emitter.swirledBefore : emitter.swirled;
        place += stirredAt(emitter, place, swirled, isBefore) * (emitter.swirls * age / life);
    }

    return place;
}

public Moment momentAt(Emitted emitter, float share)
{
    bool isYoung = share < emitter.ripe;
    Moment from = emitter.moments[isYoung ? 0 : 1];
    Moment to = emitter.moments[isYoung ? 1 : 2];
    float along = isYoung
        ? share / max(emitter.ripe, 1e-6)
        : saturate((share - emitter.ripe) / max(1.0 - emitter.ripe, 1e-6));
    Moment moment;

    moment.colour = lerp(from.colour, to.colour, along);
    moment.half = lerp(from.half, to.half, along);
    moment.glow = lerp(from.glow, to.glow, along);
    moment.opacity = lerp(from.opacity, to.opacity, along);

    return moment;
}

public bool isInView(float3 place, float reach, float nearest)
{
    float ahead = dot(place, frame.forward);
    float2 wide = float2(length(frame.rightward), length(frame.downward));
    float2 aside = abs(float2(dot(place, frame.rightward), dot(place, frame.downward))) / wide;

    return ahead + reach > nearest && all(aside - wide * ahead <= reach * sqrt(1.0 + wide * wide));
}
