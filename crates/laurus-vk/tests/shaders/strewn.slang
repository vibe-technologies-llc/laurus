import shared.geometry;

struct Strewing
{
    uint2 bottom;
    uint count;
    uint2 firstIndices;
    uint said;
};

struct Drawn
{
    uint indices;
    uint times;
    uint firstIndex;
    uint firstCorner;
    uint number;
};

struct Standing
{
    float4 rows[3];
    uint number;
    uint flags;
    uint2 bottom;
};

[[vk::binding(0, 0)]] RWStructuredBuffer<Placing> placings;
[[vk::binding(1, 0)]] RWStructuredBuffer<Standing> standing;
[[vk::binding(2, 0)]] RWStructuredBuffer<Drawn> drawn;
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> counts;
[[vk::push_constant]] Strewing strewing;

static const uint A_ROW = 4;
static const uint INDICES = 6;
static const uint DRAWS = 2;
static const uint SEEN_BY_EVERY_RAY = 0xff000000;
static const uint SEEN_FROM_BOTH_SIDES = 0x01000000;

[shader("compute")]
[numthreads(4, 1, 1)]
void strewMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x >= strewing.count)
    {
        return;
    }

    float2 to = (float2(at.x % A_ROW, at.x / A_ROW) + 0.5) / float(A_ROW) * 2.0 - 1.0;
    float4 rows[3] = {
        float4(0.2, 0.0, 0.0, to.x),
        float4(0.0, 0.2, 0.0, to.y),
        float4(0.0, 0.0, 0.2, 0.1) };
    Standing stands;

    placings[at.x].clipFromObject = float3x4(rows[0], rows[1], rows[2]);

    stands.rows = rows;
    stands.number = at.x | SEEN_BY_EVERY_RAY;
    stands.flags = SEEN_FROM_BOTH_SIDES;
    stands.bottom = strewing.bottom;

    standing[at.x] = stands;

    if (at.x == 0)
    {
        counts[0] = 0;
        counts[1] = strewing.said;
    }

    if (at.x < DRAWS)
    {
        uint half = strewing.count / DRAWS;
        Drawn draws = { INDICES, half, strewing.firstIndices[at.x], 0, at.x * half };

        drawn[at.x] = draws;
    }
}
