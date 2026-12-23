import generated.stillness;
import shared.laidover;
import shared.lighting;
import shared.overhead;
import shared.slots;
import shared.viewed;
import shared.world;

public struct Roofing
{
    public int2 movedNear;
    public int2 movedFar;
    public uint isFresh;
    public uint turn;
};

static const uint TURNS = 32;
static const uint A_TURN_LATER_A_ROW = 5;
static const float FROM_ABOVE = 3000.0;
static const float TO_BENEATH = 6000.0;
static const float LOW_GROWTH = 1.5;
static const float HALF_CUT = 0.5;

static const uint WHAT_STANDS = 0;
static const uint WHAT_IS_NOT_STREWN = 1;
static const uint WHAT_MOVES = 2;

[[vk::binding(20, 0)]] RWStructuredBuffer<uint> written;
[[vk::push_constant]] Roofing roofing;

struct Topmost
{
    float high;
    bool isStrewn;
};

bool isOf<let AMONG : uint>(uint slot)
{
    bool isStrewn = instances[slot].thing == NO_THING;
    bool moves = instances[slot].stillness == MOVES;

    switch (AMONG)
    {
        case WHAT_STANDS:
            return isStrewn || !moves;
        case WHAT_IS_NOT_STREWN:
            return !isStrewn && !moves;
        default:
            return !isStrewn && moves;
    }
}

Topmost topmostOver<let AMONG : uint>(float2 at)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Topmost topmost;

    ray.Origin = float3(at.x, FROM_ABOVE, at.y);
    ray.Direction = float3(0.0, -1.0, 0.0);
    ray.TMin = 0.0;
    ray.TMax = TO_BENEATH;

    query.TraceRayInline(traced, RAY_FLAG_FORCE_NON_OPAQUE, AMONG == WHAT_MOVES ? MOVES : NOT_CUT, ray);

    while (query.Proceed())
    {
        uint slot = query.CandidateInstanceID();

        if (isOf<AMONG>(slot)
            && !isPassedBy(
                slot,
                query.CandidatePrimitiveIndex(),
                query.CandidateTriangleBarycentrics(),
                0.0,
                HALF_CUT))
        {
            query.CommitNonOpaqueTriangleHit();
        }
    }

    bool isThere = query.CommittedStatus() == COMMITTED_TRIANGLE_HIT;

    topmost.high = isThere ? FROM_ABOVE - query.CommittedRayT() : NOTHING_OVERHEAD;
    topmost.isStrewn = isThere && instances[query.CommittedInstanceID()].thing == NO_THING;

    return topmost;
}

float highestOfWhatStands(float2 at)
{
    Topmost topmost = topmostOver<WHAT_STANDS>(at);

    if (topmost.isStrewn)
    {
        float ground = topmostOver<WHAT_IS_NOT_STREWN>(at).high;

        return topmost.high - ground < LOW_GROWTH ? ground : topmost.high;
    }

    return topmost.high;
}

uint kept(float high)
{
    return asuint(high > NOTHING_OVERHEAD ? high + frame.weather.above : NOTHING_OVERHEAD);
}

int2 besideTheEye(uint2 texel, uint across, float2 eye)
{
    int2 half = int(across / 2);

    return ((int2(texel) - int2(floor(eye)) + half) & int(across - 1)) - half;
}

float2 middleOf(int2 beside, float2 eye, float metres)
{
    return (float2(beside) + 0.5 - (eye - floor(eye))) * metres;
}

bool isLookedAt(uint2 texel, int2 beside, int2 moved)
{
    int half = int(TEXELS_ACROSS / 2);
    int2 before = beside + moved;

    return roofing.isFresh != 0
        || any(before < -half)
        || any(before >= half)
        || ((texel.x + texel.y * A_TURN_LATER_A_ROW) % TURNS) == roofing.turn % TURNS;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(group) * SLOTS_OF_A_GROUP + thread;

    if (number >= FIRST_OF_WHAT_MOVES)
    {
        return;
    }

    bool isFar = number >= FIRST_FAR;
    uint within = number % FIRST_FAR;
    uint2 texel = uint2(within % TEXELS_ACROSS, within / TEXELS_ACROSS);
    float2 eye = isFar ? frame.weather.eyeFar : frame.weather.eyeNear;
    int2 beside = besideTheEye(texel, TEXELS_ACROSS, eye);

    if (isLookedAt(texel, beside, isFar ? roofing.movedFar : roofing.movedNear))
    {
        written[number] = kept(highestOfWhatStands(middleOf(beside, eye, isFar ? METRES_FAR : METRES_NEAR)));
    }
}

[shader("compute")]
[numthreads(64, 1, 1)]
void movingMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint within = numberOf(group) * SLOTS_OF_A_GROUP + thread;

    if (within >= TEXELS_ACROSS_WHAT_MOVES * TEXELS_ACROSS_WHAT_MOVES)
    {
        return;
    }

    uint2 texel = uint2(within % TEXELS_ACROSS_WHAT_MOVES, within / TEXELS_ACROSS_WHAT_MOVES);
    float2 eye = frame.weather.eyeNear;
    int2 beside = besideTheEye(texel, TEXELS_ACROSS_WHAT_MOVES, eye);

    written[FIRST_OF_WHAT_MOVES + within] = kept(topmostOver<WHAT_MOVES>(middleOf(beside, eye, METRES_NEAR)).high);
}
