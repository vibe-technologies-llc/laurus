import shared.fog;
import shared.shape;
import shared.viewed;
import shared.world;
import shared.laidover;

public struct Plumb
{
    public float3 from;
    public float farthest;
    public float3 toward;
    public float climbs;
    public float3 itselfFrom;
    public float high;
    public float3 itselfToward;
    public uint itself;
};

public struct Plumbing
{
    public uint lines;
    public uint across;
    public uint down;
};

static const uint EVERY_KIND = 0xff;
static const float A_HAIR = 0.001;
static const float HALF_THERE = 0.5;
static const float MET_NOTHING = -1.0;
static const float IS_NOT_THERE = -2.0;

[[vk::binding(5, 0)]] RaytracingAccelerationStructure traced;
[[vk::binding(6, 0)]] StructuredBuffer<Plumb> plumbs;
[[vk::binding(7, 0)]] StructuredBuffer<uint> things;
[[vk::binding(8, 0)]] [[vk::image_format("rgba32f")]] RWTexture2D<float4> met;
[[vk::push_constant]] Plumbing plumbing;

bool isAmong(uint thing, uint listed)
{
    uint least = listed + 1;
    uint end = least + things[listed];

    while (least < end)
    {
        uint middle = (least + end) / 2;

        if (things[middle] == thing)
        {
            return true;
        }

        if (things[middle] < thing)
        {
            least = middle + 1;
        }
        else
        {
            end = middle;
        }
    }

    return false;
}

struct Crossing
{
    float far;
    uint slot;
    float3 facing;

    static Crossing none()
    {
        Crossing crossing;

        crossing.far = WITHOUT_END;
        crossing.slot = 0;
        crossing.facing = 0.0;

        return crossing;
    }
};

bool isAHole(uint slot, uint triangle, float2 between)
{
    Instance instance = instances[slot];
    Material material = materials[instance.material];

    if ((material.flags & (CUT_BELOW | CUT_BY_CHANCE)) == 0)
    {
        return false;
    }

    if (CODES_CUT && isCutByCode(material))
    {
        return alphaMetByCode(slot, triangle, between) <= HALF_THERE;
    }

    uint3 corners = cornersOf(instance, triangle);
    float2 at = textureAt(instance, corners.x) * (1.0 - between.x - between.y)
        + textureAt(instance, corners.y) * between.x
        + textureAt(instance, corners.z) * between.y;
    Reach reach;

    reach.over = 0.0;
    reach.under = 0.0;
    reach.level = 0.0;

    return isCutAway(tinted(material, instance, triangle, between), at, reach, HALF_THERE);
}

float3 outwardOf(uint slot, uint triangle, float2 between)
{
    Instance instance = instances[slot];
    Reached reached = reachedIn(instance, triangleOf(instance, triangle), between);

    return dot(reached.facing, reached.normal) < 0.0 ? -reached.facing : reached.facing;
}

Crossing crossed(float3 from, float3 toward, float2 between, uint itself, bool isOfItself, float leftBefore)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Crossing crossing = Crossing.none();

    ray.Origin = from;
    ray.Direction = toward;
    ray.TMin = between.x;
    ray.TMax = between.y;

    query.TraceRayInline(traced, RAY_FLAG_FORCE_NON_OPAQUE, EVERY_KIND, ray);

    while (query.Proceed())
    {
        uint slot = query.CandidateInstanceID();
        uint thing = instances[slot].thing;
        uint triangle = query.CandidatePrimitiveIndex();
        float2 within = query.CandidateTriangleBarycentrics();
        bool isPassed = thing == NO_THING
            || isAmong(thing, itself) != isOfItself
            || isAHole(slot, triangle, within)
            || (query.CandidateTriangleRayT() < leftBefore
                && dot(outwardOf(slot, triangle, within), toward) > 0.0);

        if (!isPassed)
        {
            query.CommitNonOpaqueTriangleHit();
        }
    }

    if (query.CommittedStatus() == COMMITTED_TRIANGLE_HIT)
    {
        crossing.far = query.CommittedRayT();
        crossing.slot = query.CommittedInstanceID();
        crossing.facing = outwardOf(
            crossing.slot,
            query.CommittedPrimitiveIndex(),
            query.CommittedTriangleBarycentrics());
        crossing.facing *= dot(crossing.facing, toward) > 0.0 ? -1.0 : 1.0;
    }

    return crossing;
}

struct Landing
{
    float4 met;
    float instance;

    static Landing missing(float kind)
    {
        Landing landing;

        landing.met = float4(0.0, kind, 0.0, 0.0);
        landing.instance = 0.0;

        return landing;
    }
};

Landing metBy(Plumb plumb)
{
    float beneath = 0.0;
    float climbs = plumb.climbs;

    if (plumb.high > 0.0)
    {
        Crossing under = crossed(
            plumb.itselfFrom,
            plumb.itselfToward,
            float2(0.0, plumb.high),
            plumb.itself,
            true,
            0.0);

        if (under.far == WITHOUT_END)
        {
            return Landing.missing(IS_NOT_THERE);
        }

        Crossing over = crossed(
            plumb.itselfFrom,
            plumb.itselfToward,
            float2(under.far + A_HAIR, plumb.high),
            plumb.itself,
            true,
            0.0);

        beneath = under.far;
        climbs = max(climbs, max(over.far == WITHOUT_END ? 0.0 : (over.far - under.far) * 0.5, A_HAIR));
    }

    Crossing below = crossed(
        plumb.from - plumb.toward * (beneath + climbs),
        plumb.toward,
        float2(0.0, climbs + plumb.farthest),
        plumb.itself,
        false,
        climbs - A_HAIR);

    if (below.far == WITHOUT_END)
    {
        return Landing.missing(MET_NOTHING);
    }

    Landing landing;

    landing.met = float4(below.far - climbs, float(instances[below.slot].thing), folded(below.facing));
    landing.instance = float(below.slot);

    return landing;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    uint number = at.y * plumbing.across + at.x;

    if (at.x < plumbing.across && number < plumbing.lines)
    {
        Landing landing = metBy(plumbs[number]);

        met[at.xy] = landing.met;
        met[at.xy + uint2(0, plumbing.down)] = float4(landing.instance, 0.0, 0.0, 0.0);
    }
}
