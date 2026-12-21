import shared.chance;
import shared.puffs;
import shared.shape;
import shared.slots;
import shared.viewed;

public struct Wafting
{
    public uint emitters;
    public uint puffs;
    public uint line;
    public float nearest;
};

static const uint MOST_KNOTS_HALVED = 8;
static const uint MOST_EMITTERS_HALVED = 9;
static const float HARDLY_DRAGGED = 1e-2;
static const float DRAG_THE_WIND_NEEDS = 1e-2;
static const float SMALLER_BY = 0.5;
static const int KNOTS_OF_A_SWIRL = 64;
static const float CORNERS_ARE_FARTHER_BY = sqrt(2.0);

[[vk::binding(1, 0)]] StructuredBuffer<Emitted> emitters;
[[vk::binding(2, 0)]] StructuredBuffer<Knot> knots;
[[vk::binding(3, 0)]] RWStructuredBuffer<Puff> puffs;
[[vk::binding(4, 0)]] RWStructuredBuffer<uint> line;
[[vk::push_constant]] Wafting wafting;

struct Born
{
    float3 at;
    float ago;
    float3 along;
    float3 blown;
    float3 lagging;
    float turned;
};

struct Slowed
{
    float left;
    float gone;
    float fallen;

    static Slowed by(float drag, float age)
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

float3 turnedBy(float4 turn, float3 along)
{
    float3 half = cross(turn.xyz, along) * 2.0;

    return along + half * turn.w + cross(turn.xyz, half);
}

uint emitterOf(uint number)
{
    uint first = 0;
    uint past = wafting.emitters;

    for (uint halved = 0; halved < MOST_EMITTERS_HALVED && past - first > 1; halved++)
    {
        uint middle = (first + past) / 2;

        if (emitters[middle].firstPuff <= number)
        {
            first = middle;
        }
        else
        {
            past = middle;
        }
    }

    return first;
}

float3 anywhereIn(Emitted emitter, inout Chance chance)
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

float3 alongItsSpread(Emitted emitter, inout Chance chance)
{
    float2 two = chance.two();
    float height = lerp(1.0, emitter.cosineOfTheSpread, two.x);
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = 2.0 * PI * two.y;

    return float3(out * cos(around), height, out * sin(around));
}

Born born(Emitted emitter, uint birth, inout Chance chance)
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
    float4 turn = normalize(lerp(before.turned, after.turned, share));
    Born born;

    born.at = lerp(before.at, after.at, share) + turnedBy(turn, anywhereIn(emitter, chance));
    born.along = turnedBy(turn, alongItsSpread(emitter, chance));
    born.ago = lerp(before.ago, after.ago, share);
    born.blown = lerp(before.blown, after.blown, share);
    born.lagging = lerp(before.lagging, after.lagging, share);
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

float3 swirlAbout(float3 at)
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

float3 placeAt(Emitted emitter, Born born, float speed, float life, float age, float ago, bool isBefore)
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
        float3 at = place * emitter.swirlsPerMetre + emitter.swirlsFrom - float3(0.0, swirled, 0.0);

        place += swirlAbout(at) * (emitter.swirls * age / life);
    }

    return place;
}

Moment momentAt(Emitted emitter, float share)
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

bool isInView(float3 place, float reach)
{
    float ahead = dot(place, frame.forward);
    float2 wide = float2(length(frame.rightward), length(frame.downward));
    float2 aside = abs(float2(dot(place, frame.rightward), dot(place, frame.downward))) / wide;

    return ahead + reach > wafting.nearest && all(aside - wide * ahead <= reach * sqrt(1.0 + wide * wide));
}

uint waftedInto(uint number)
{
    uint which = emitterOf(number);
    Emitted emitter = emitters[which];
    uint birth = emitter.firstBirth + (number - emitter.firstPuff);
    Chance chance = Chance.of(uint2(birth, emitter.seed), 0, 11);
    Born born = born(emitter, number - emitter.firstPuff, chance);
    float life = emitter.life * (1.0 - emitter.varies * chance.one());
    float speed = emitter.speed * (1.0 - emitter.varies * chance.one());
    float smaller = 1.0 - emitter.varies * SMALLER_BY * chance.one();
    float spin = emitter.spin * (chance.one() * 2.0 - 1.0);
    float age = born.ago;
    float share = age / life;
    Puff puff = {};

    puff.emitter = which;

    if (age < 0.0 || share >= 1.0)
    {
        puffs[number] = puff;

        return DEAD;
    }

    Moment moment = momentAt(emitter, share);
    float ageBefore = max(age - emitter.since, 0.0);

    puff.place = placeAt(emitter, born, speed, life, age, 0.0, false);
    puff.placeBefore = placeAt(emitter, born, speed, life, ageBefore, age - ageBefore, true) + frame.movedBy;
    puff.half = moment.half * smaller;
    puff.opacity = moment.opacity;
    puff.colour = moment.colour;
    puff.glow = moment.glow;
    puff.share = share;
    puff.turned = born.turned + spin * age;

    if (emitter.streaks > 0.0)
    {
        Slowed before = Slowed.by(emitter.drag, max(age - emitter.streaks, 0.0));
        Slowed slowed = Slowed.by(emitter.drag, age);

        puff.streak = born.along * (speed * (slowed.gone - before.gone))
            + emitter.falls * (slowed.fallen - before.fallen);

        if (emitter.drag > DRAG_THE_WIND_NEEDS)
        {
            float3 carried = (emitter.laggingNow - born.lagging * slowed.left) * emitter.drag;

            puff.streak += carried * min(emitter.streaks, age);
        }
    }

    bool isSeen = puff.opacity > 0.0
        && puff.half > 0.0
        && isInView(puff.place, puff.half * CORNERS_ARE_FARTHER_BY + length(puff.streak));

    puff.opacity = isSeen ? puff.opacity : 0.0;
    puffs[number] = puff;

    return isSeen ? inLine(dot(puff.place, frame.forward), number) : DEAD;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(at) * SLOTS_OF_A_GROUP + thread;

    if (number < wafting.line)
    {
        line[number] = number < wafting.puffs ? waftedInto(number) : DEAD;
    }
}
