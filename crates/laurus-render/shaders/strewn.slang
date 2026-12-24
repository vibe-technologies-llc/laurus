import generated.stillness;
import shared.boxed;
import shared.clusters;
import shared.laidover;
import shared.shape;
import shared.slots;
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
    uint firstSlotBefore;
    uint countBefore;
    float allWithin;
    float widensTo;
    float bows;
    float largest;
    float yields;
    uint firstTrod;
    uint trod;
    uint firstTrodBefore;
    uint trodBefore;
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
    uint beside;
    float from;
    uint count;
    uint kind;
    float3 boxCentre;
    float3 boxHalves;
};

struct Share
{
    uint crowd;
    uint first;
};

struct Trod
{
    float3 from;
    float radius;
    float3 to;
    float2 risen;
};

struct Lying
{
    float2 toward;
    float share;
};

struct Blown
{
    float2 gustsAt;
    float2 fluttersAt;
    uint firstTrod;
    uint trod;
    float2 itself;
};

struct Strewing
{
    float2 blows;
};

[[vk::binding(5, 0)]] StructuredBuffer<Crowd> crowds;
[[vk::binding(6, 0)]] StructuredBuffer<Detail> details;
[[vk::binding(7, 0)]] StructuredBuffer<Share> shares;
[[vk::binding(8, 0)]] RWStructuredBuffer<Instance> allInstances;
[[vk::binding(9, 0)]] RWStructuredBuffer<Standing> allStanding;
[[vk::binding(10, 0)]] RWStructuredBuffer<Boxed> allBoxes;
[[vk::binding(11, 0)]] StructuredBuffer<Trod> trods;
[[vk::push_constant]] Strewing strewing;

static const uint NO_CROWD = 0xffffffff;
static const uint WORDS_OF_A_SPRIG = 4;
static const float WHOLE = 65535.0;
static const float GROWS_OVER = 0.17;
static const uint LATTICE = 255;
static const float METRES_OF_A_GUST = 14.0;
static const float METRES_OF_A_FLUTTER = 1.7;
static const float LEAST_OF_A_GUST = 0.25;
static const float MOST_OF_A_GUST = 1.5;
static const float FLUTTERS_BY = 0.35;
static const float LIES_WITHIN = 0.8;
static const float STANDS_PAST = 1.4;
static const float SHARE_OF_IT_THAT_IS_STOOD_ON = 0.6;
static const float PUSHED_AHEAD = 0.7;
static const float LIES_LEANING = 2.6;
static const float LEAST_OF_A_PUSH = 0.2;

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

Lying lyingAt(uint first, uint count, float3 place, float2 itself)
{
    Lying lying;
    float2 pushed = 0.0;
    float high = itself.x;
    float widened = itself.y * SHARE_OF_IT_THAT_IS_STOOD_ON;

    lying.toward = 0.0;
    lying.share = 0.0;

    for (uint number = 0; number < count; number++)
    {
        Trod trod = trods[first + number];
        float3 goes = trod.to - trod.from;
        float across = dot(goes.xz, goes.xz);
        float along = saturate(dot(place.xz - trod.from.xz, goes.xz) / max(across, 1e-8));
        float3 foot = trod.from + goes * along;
        float2 aside = (place.xz - foot.xz) / (trod.radius + widened);
        float off = max(abs(foot.y - place.y) / max(high, 1e-4) - 0.5, 0.0);
        float risen = lerp(trod.risen.x, trod.risen.y, along);
        float under = (1.0 - smoothstep(LIES_WITHIN, STANDS_PAST, length(aside)))
            * (1.0 - smoothstep(0.0, 1.0, off))
            * (1.0 - smoothstep(0.0, 1.0, risen));

        if (under <= 0.0)
        {
            continue;
        }

        float2 toward = aside + goes.xz * (PUSHED_AHEAD / max(sqrt(across), 1e-4));

        pushed += toward * (under / max(length(toward), LEAST_OF_A_PUSH));
        lying.share = max(lying.share, under);
    }

    lying.toward = pushed * (lying.share / max(length(pushed), LEAST_OF_A_PUSH * max(lying.share, 1e-4)));

    return lying;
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

float3x4 standsAt(Crowd crowd, float4 grid, Sprig sprig, float3x4 worldFromBed, Blown blown)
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
    float2 bent = bentBy(crowd, aside.xz, blown.gustsAt, blown.fluttersAt);

    if (blown.trod > 0)
    {
        Lying lying = lyingAt(blown.firstTrod, blown.trod, place, blown.itself * (tall * size));

        bent = bent * (1.0 - lying.share * crowd.yields) + lying.toward * (LIES_LEANING * crowd.yields);
    }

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
    Share share = shares[numberOf(group)];

    if (share.crowd == NO_CROWD)
    {
        return;
    }

    Crowd crowd = crowds[share.crowd];
    uint member = share.first + thread;
    uint slot = crowd.firstSlot + member;

    if (member >= crowd.count)
    {
        allStanding[slot] = Standing.nothing();
        allBoxes[slot] = Boxed.nothing();

        return;
    }

    Sprig sprig = Sprig.of(crowd, member);
    uint which = detailOf(crowd, sprig);
    Detail detail = details[which];
    Detail finest = details[crowd.firstDetail];
    float3 halves = finest.boxHalves * finest.grid.w;
    float2 itself = float2(
        finest.grid.y + (finest.boxCentre.y + finest.boxHalves.y) * finest.grid.w,
        max(halves.x, halves.z));
    Instance instance;

    instance.worldFromGrid = standsAt(
        crowd,
        detail.grid,
        sprig,
        crowd.worldFromBed,
        Blown(crowd.gustsAt, crowd.fluttersAt, crowd.firstTrod, crowd.trod, itself));
    instance.worldFromGridBefore = standsAt(
        crowd,
        detail.grid,
        sprig,
        crowd.worldFromBedBefore,
        Blown(crowd.gustsAtBefore, crowd.fluttersAtBefore, crowd.firstTrodBefore, crowd.trodBefore, itself));
    instance.corners = detail.corners;
    instance.cornersBefore = detail.corners;
    instance.indices = detail.indices;
    instance.material = detail.material;
    instance.firstLight = NO_LIGHT;
    instance.boughs = 0;
    instance.slotAmongTheBoughs = 0;
    instance.beside = detail.beside;
    instance.stillness = MOVES;
    instance.thing = NO_THING;
    instance.clusters = NO_CLUSTERS;
    instance.coarseFrom = NOTHING_COARSE;

    float3x4 rows = instance.worldFromGrid;
    bool isGone = all(rows[1].xyz == 0.0);
    Boxed boxed;

    boxed.worldFromBox = boxedIn(rows, detail.boxCentre, detail.boxHalves);
    boxed.firstIndex = detail.indices;
    boxed.indices = isGone ? 0 : detail.count;
    boxed.kind = detail.kind;
    boxed.slotBefore = member < crowd.countBefore ? crowd.firstSlotBefore + member : STOOD_NOWHERE;

    uint letsLightSeep = (materials[detail.material].flags & SEEPS) != 0 ? LETS_LIGHT_SEEP : 0;

    allInstances[slot] = instance;
    allStanding[slot] = Standing.of(
        rows,
        slot,
        isGone ? uint2(0) : detail.bottom,
        MOVES | letsLightSeep);
    allBoxes[slot] = boxed;
}
