import shared.puffs;
import shared.overhead;
import shared.shape;
import shared.slots;
import shared.viewed;
import shared.wafting;

public struct Falling
{
    public uint firstPuff;
    public uint puffs;
    public uint curtains;
    public float nearest;
};

public struct Curtain
{
    public float3 from;
    public float metres;
    public float3 ahead;
    public int periods;
    public float3 moved;
    public float half;
    public float3 streak;
    public float opacity;
    public uint firstPuff;
    public uint puffs;
    public uint emitter;
    public uint kind;
    public float seconds;
    public float since;
    public float sways;
    public uint seed;
};

static const uint DROPS = 0;
static const uint FLAKES = 1;
static const uint SPLASHES = 2;
static const float FADES_FROM = 0.75;
static const float GONE_WITHIN = 0.3;
static const float WHOLE_FROM = 1.5;
static const float SECONDS_OF_A_ROUND = 64.0;
static const float MOST_ROUNDS_A_FLAKE_SWAYS = 24.0;
static const float LEAST_ROUNDS_A_FLAKE_SWAYS = 8.0;
static const float VARIES_BY = 0.35;
static const float SECONDS_OF_A_SPLASH = 0.2;
static const float SPLASHES_AS_FAST_AS = 0.8;
static const float SPLASHES_FALL_BY = 4.9;
static const float SPLASHES_GROW_TO = 2.5;
static const float GROUND_STRAYS_LESS_THAN = 0.12;
static const float SNOW_GIVES_BACK = 0.95;
static const float RAIN_GIVES_BACK = 0.9;

[[vk::binding(30, 0)]] StructuredBuffer<Curtain> curtains;
[[vk::push_constant]] Falling falling;

struct Hashed
{
    uint word;

    static Hashed of(uint seed, uint number, int generation)
    {
        Hashed hashed;

        hashed.word = seed * 2654435769u ^ number * 1597334677u ^ uint(generation) * 3812015801u;

        return hashed;
    }

    [mutating]
    float next()
    {
        word = word * 747796405u + 2891336453u;

        uint mixed = ((word >> ((word >> 28) + 4)) ^ word) * 277803737u;

        mixed = (mixed >> 22) ^ mixed;

        return float(mixed >> 8) / 16777216.0;
    }
};

float2 swayedAt(float seconds, float2 begins, float2 rounds)
{
    return sin((seconds / SECONDS_OF_A_ROUND * rounds + begins) * 2.0 * PI);
}

bool isPlaced(Curtain curtain, uint number, inout Puff puff)
{
    Hashed own = Hashed.of(curtain.seed, number, 0);
    float phase = own.next();
    float smaller = 1.0 - VARIES_BY * own.next();
    float3 ahead = curtain.ahead / curtain.metres;

    if (curtain.kind == SPLASHES)
    {
        float along = phase + curtain.from.y;
        float share = frac(along);
        float age = share * SECONDS_OF_A_SPLASH;
        Hashed now = Hashed.of(curtain.seed, number, curtain.periods + int(floor(along)));
        float2 at = float2(now.next(), now.next()) + curtain.from.xz - ahead.xz;
        float3 place = 0.0;

        place.xz = (at - round(at) + ahead.xz) * curtain.metres;

        if (!standsAlikeAround(place, GROUND_STRAYS_LESS_THAN, place.y))
        {
            return false;
        }

        float rises = age * (SPLASHES_AS_FAST_AS - SPLASHES_FALL_BY * age);

        place.y += max(rises, 0.0) * smaller + puff.half;
        puff.place = place;
        puff.placeBefore = place + frame.movedBy;
        puff.half = curtain.half * smaller * lerp(1.0, SPLASHES_GROW_TO, share);
        puff.opacity = curtain.opacity * (1.0 - share);
        puff.streak = 0.0;

        return true;
    }

    float down = phase + curtain.from.y - ahead.y;
    float wrapped = round(down);
    Hashed now = Hashed.of(curtain.seed, number, -int(wrapped) - curtain.periods);
    float3 at;

    at.y = down - wrapped;
    at.xz = float2(now.next(), now.next()) + curtain.from.xz - ahead.xz;
    at.xz -= round(at.xz);
    puff.place = (at + ahead) * curtain.metres;
    puff.placeBefore = puff.place - curtain.moved;
    puff.half = curtain.half * smaller;
    puff.streak = curtain.streak;
    puff.opacity = curtain.opacity;

    if (curtain.sways > 0.0)
    {
        float2 begins = float2(now.next(), now.next());
        float2 rounds = round(lerp(
            float2(LEAST_ROUNDS_A_FLAKE_SWAYS),
            float2(MOST_ROUNDS_A_FLAKE_SWAYS),
            float2(own.next(), own.next())));
        float2 swayed = swayedAt(curtain.seconds, begins, rounds) * curtain.sways;
        float2 swayedBefore = swayedAt(curtain.seconds - curtain.since, begins, rounds) * curtain.sways;

        puff.place.xz += swayed;
        puff.placeBefore.xz += swayedBefore;
    }

    puff.placeBefore += frame.movedBy;

    float3 toTheEdge = abs(at) * 2.0;
    float edge = max(max(toTheEdge.x, toTheEdge.y), toTheEdge.z);

    puff.opacity *= (1.0 - smoothstep(FADES_FROM, 1.0, edge))
        * smoothstep(GONE_WITHIN, WHOLE_FROM, length(puff.place));

    return true;
}

Curtain curtainOf(uint number, out uint which)
{
    which = 0;

    while (which + 1 < falling.curtains && curtains[which + 1].firstPuff <= number)
    {
        which++;
    }

    return curtains[which];
}

uint fallenInto(uint number)
{
    uint which;
    Curtain curtain = curtainOf(number, which);
    Puff puff = {};

    puff.half = curtain.half;
    puff.emitter = curtain.emitter;
    puff.colour = curtain.kind == FLAKES ? SNOW_GIVES_BACK : RAIN_GIVES_BACK;

    bool isThere = isPlaced(curtain, number - curtain.firstPuff, puff)
        && puff.opacity > 0.0
        && isInView(puff.place, puff.half * CORNERS_ARE_FARTHER_BY + length(puff.streak), falling.nearest)
        && (curtain.kind == SPLASHES || puff.place.y > highestOver(puff.place));

    puff.opacity = isThere ? puff.opacity : 0.0;
    puffs[number] = puff;

    return isThere ? inLine(dot(puff.place, frame.forward), number) : DEAD;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint within = numberOf(at) * SLOTS_OF_A_GROUP + thread;

    if (within < falling.puffs)
    {
        line[falling.firstPuff + within] = fallenInto(falling.firstPuff + within);
    }
}
