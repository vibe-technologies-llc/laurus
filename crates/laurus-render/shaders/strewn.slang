import shared.shape;
import shared.strewing;
import shared.world;

struct Crowd
{
    float3x4 worldFromBed;
    float3x4 worldFromBedBefore;
    float4 bed;
    uint firstDetail;
    uint details;
    uint sprigs;
    uint firstSlot;
    uint count;
    float allWithin;
    float widensTo;
    float bows;
    float largest;
    float2 gustsAt;
    float2 gustsAtBefore;
    float2 fluttersAt;
    float2 fluttersAtBefore;
};

struct Detail
{
    float4 grid;
    uint2 bottom;
    uint corners;
    uint indices;
    uint material;
    uint firstListed;
    float from;
};

struct Share
{
    uint crowd;
    uint first;
};

struct Standing
{
    float4 rows[3];
    uint number;
    uint flags;
    uint2 bottom;
};

struct Strewing
{
    float3 forward;
    uint placings;
    float3 rightward;
    float wide;
    float3 downward;
    float tall;
    float2 blows;
};

[[vk::binding(5, 0)]] StructuredBuffer<Instance> placedInstances;
[[vk::binding(6, 0)]] StructuredBuffer<Standing> placedStanding;
[[vk::binding(7, 0)]] StructuredBuffer<Crowd> crowds;
[[vk::binding(8, 0)]] StructuredBuffer<Share> shares;
[[vk::binding(9, 0)]] RWStructuredBuffer<Instance> allInstances;
[[vk::binding(10, 0)]] RWStructuredBuffer<Standing> allStanding;
[[vk::binding(11, 0)]] StructuredBuffer<Detail> details;
[[vk::binding(12, 0)]] RWStructuredBuffer<Drawn> drawn;
[[vk::binding(13, 0)]] RWStructuredBuffer<uint> listed;
[[vk::push_constant]] Strewing strewing;

static const uint OF_THE_PLACINGS = 0xffffffff;
static const uint WORDS_OF_A_SPRIG = 4;
static const uint SEEN_BY_EVERY_RAY = 0xff000000;
static const uint SEEN_FROM_BOTH_SIDES = 0x01000000;
static const float WHOLE = 65535.0;
static const float REACHES_PAST = 1.01;
static const float GROWS_OVER = 0.17;
static const uint LATTICE = 255;
static const float METRES_OF_A_GUST = 14.0;
static const float METRES_OF_A_FLUTTER = 1.7;
static const float LEAST_OF_A_GUST = 0.25;
static const float MOST_OF_A_GUST = 1.5;
static const float FLUTTERS_BY = 0.35;

struct Sprig
{
    float3 at;
    float3 up;
    float turn;
    float size;
    float goesAt;

    static Sprig of(Crowd crowd, uint member)
    {
        uint from = crowd.sprigs + member * WORDS_OF_A_SPRIG;
        uint4 words = uint4(heap[from], heap[from + 1], heap[from + 2], heap[from + 3]);
        Sprig sprig;

        sprig.at = crowd.bed.xyz
            + float3(unstepped(words.x, 0), unstepped(words.y, 0), unstepped(words.x, 16)) * crowd.bed.w;
        sprig.size = float(words.y >> 16) / WHOLE * crowd.largest;
        sprig.turn = float(words.z & 0xffff) / WHOLE * 2.0 * PI;
        sprig.goesAt = float(words.z >> 16) / WHOLE;
        sprig.up = unfolded(float2(unstepped(words.w, 0), unstepped(words.w, 16)));

        return sprig;
    }
};

float unstepped(uint word, uint shift)
{
    return max(float(int(word << (16 - shift)) >> 16) / 32767.0, -1.0);
}

float knotAt(int2 at)
{
    return scrambledAt(at & int(LATTICE));
}

float blowing(float2 at)
{
    int2 first = int2(floor(at));
    float2 within = at - float2(first);
    float2 eased = within * within * (3.0 - 2.0 * within);

    return lerp(
        lerp(knotAt(first), knotAt(first + int2(1, 0)), eased.x),
        lerp(knotAt(first + int2(0, 1)), knotAt(first + int2(1, 1)), eased.x),
        eased.y);
}

float2 bentBy(Crowd crowd, float2 aside, float2 gustsAt, float2 fluttersAt)
{
    float gust = blowing(gustsAt + aside / METRES_OF_A_GUST);
    float flutter = blowing(fluttersAt + aside / METRES_OF_A_FLUTTER) - 0.5;
    float2 blows = strewing.blows * crowd.bows;

    return blows * lerp(LEAST_OF_A_GUST, MOST_OF_A_GUST, gust * gust)
        + (blows * flutter + float2(-blows.y, blows.x) * flutter * 0.7) * FLUTTERS_BY;
}

uint detailOf(Crowd crowd, Sprig sprig)
{
    float3x4 rows = crowd.worldFromBed;
    float3 place = placed(rows, sprig.at);
    float large = length(float3(rows[0].y, rows[1].y, rows[2].y)) * sprig.size;
    uint found = 0;

    for (uint detail = 1; detail < crowd.details; detail++)
    {
        if (length(place) >= details[crowd.firstDetail + detail].from * large)
        {
            found = detail;
        }
    }

    return crowd.firstDetail + found;
}

bool isSeen(float3x4 rows)
{
    float3 centre = float3(rows[0].w, rows[1].w, rows[2].w);
    float3 across = float3(
        length(float3(rows[0].x, rows[1].x, rows[2].x)),
        length(float3(rows[0].y, rows[1].y, rows[2].y)),
        length(float3(rows[0].z, rows[1].z, rows[2].z)));
    float radius = length(across) * REACHES_PAST;
    float away = dot(centre, strewing.forward);
    float2 tangents = float2(strewing.wide, strewing.tall);
    float2 aside = abs(float2(dot(centre, strewing.rightward), dot(centre, strewing.downward)));

    return away > -radius && all(aside <= away * tangents + sqrt(1.0 + tangents * tangents) * radius);
}

float3x4 standsAt(Crowd crowd, float4 grid, Sprig sprig, float3x4 worldFromBed, float2 gustsAt, float2 fluttersAt)
{
    float3x3 turned = float3x3(worldFromBed[0].xyz, worldFromBed[1].xyz, worldFromBed[2].xyz);
    float3 origin = float3(worldFromBed[0].w, worldFromBed[1].w, worldFromBed[2].w);
    float3 aside = mul(turned, sprig.at);
    float3 place = origin + aside;
    float away = max(length(place), 1e-3);
    float near = crowd.allWithin / away;
    float grown = smoothstep(0.0, 1.0, (near - sprig.goesAt) / max(sprig.goesAt * GROWS_OVER, 1e-6));
    float size = sprig.size * (near >= 1.0 ? 1.0 : grown);
    float wide = size * clamp(1.0 / near, 1.0, max(crowd.widensTo, 1.0));
    float3 first;
    float3 second;

    across(sprig.up, first, second);

    float3 x = first * cos(sprig.turn) + second * sin(sprig.turn);
    float3 z = cross(x, sprig.up);
    float3 up = mul(turned, sprig.up);
    float tall = length(up);
    float2 bent = bentBy(crowd, aside.xz, gustsAt, fluttersAt);

    up = normalize(up / max(tall, 1e-6) + float3(bent.x, 0.0, bent.y)) * tall * size;
    x = mul(turned, x) * wide;
    z = mul(turned, z) * wide;

    float3 at = place + x * grid.x + up * grid.y + z * grid.z;
    float half = grid.w;

    return float3x4(
        float4(x.x * half, up.x * half, z.x * half, at.x),
        float4(x.y * half, up.y * half, z.y * half, at.y),
        float4(x.z * half, up.z * half, z.z * half, at.z));
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    Share share = shares[group.x];
    uint member = share.first + thread;

    if (share.crowd == OF_THE_PLACINGS)
    {
        if (member < strewing.placings)
        {
            allInstances[member] = placedInstances[member];
            allStanding[member] = placedStanding[member];
        }

        return;
    }

    Crowd crowd = crowds[share.crowd];

    if (member >= crowd.count)
    {
        return;
    }

    Sprig sprig = Sprig.of(crowd, member);
    uint which = detailOf(crowd, sprig);
    Detail detail = details[which];
    Instance instance;

    instance.worldFromGrid = standsAt(
        crowd,
        detail.grid,
        sprig,
        crowd.worldFromBed,
        crowd.gustsAt,
        crowd.fluttersAt);
    instance.worldFromGridBefore = standsAt(
        crowd,
        detail.grid,
        sprig,
        crowd.worldFromBedBefore,
        crowd.gustsAtBefore,
        crowd.fluttersAtBefore);
    instance.corners = detail.corners;
    instance.cornersBefore = detail.corners;
    instance.indices = detail.indices;
    instance.material = detail.material;
    instance.firstLight = NO_LIGHT;
    instance.boughs = 0;
    instance.slotAmongTheBoughs = 0;

    uint slot = crowd.firstSlot + member;
    float3x4 rows = instance.worldFromGrid;
    bool isGone = all(rows[1].xyz == 0.0);
    Standing standing;

    standing.rows[0] = rows[0];
    standing.rows[1] = rows[1];
    standing.rows[2] = rows[2];
    standing.number = slot | SEEN_BY_EVERY_RAY;
    standing.flags = SEEN_FROM_BOTH_SIDES;
    standing.bottom = isGone ? uint2(0) : detail.bottom;

    allInstances[slot] = instance;
    allStanding[slot] = standing;

    if (!isGone && isSeen(rows))
    {
        uint before;

        InterlockedAdd(drawn[which].times, 1, before);

        listed[detail.firstListed + before] = slot;
    }
}
