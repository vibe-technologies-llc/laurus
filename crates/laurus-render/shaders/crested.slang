import shared.gleam;
import shared.slots;

static const float TEXELS_OF_A_GATHER_ACROSS = 2.0;
static const uint GATHERS_ACROSS_A_CREST = uint(TEXELS_OF_A_CREST / TEXELS_OF_A_GATHER_ACROSS);

[[vk::binding(27, 0)]] StructuredBuffer<Tile> tiles;
[[vk::binding(30, 0)]] Texture2D<float> lampward;
[[vk::binding(46, 0)]] SamplerState exact;
[[vk::binding(60, 0)]] RWTexture2D<float> crests;

[shader("compute")]
[numthreads(CRESTS_ACROSS_A_TILE * CRESTS_ACROSS_A_TILE, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(group);
    uint count;
    uint stride;

    tiles.GetDimensions(count, stride);

    if (number >= count)
    {
        return;
    }

    uint2 crest = tiles[number].corner / uint(TEXELS_OF_A_CREST) 
        + uint2(thread % CRESTS_ACROSS_A_TILE, thread / CRESTS_ACROSS_A_TILE);
    float2 corner = float2(crest) * TEXELS_OF_A_CREST;
    float2 size;
    float nearest = 0.0;

    lampward.GetDimensions(size.x, size.y);

    for (uint gather = 0; gather < GATHERS_ACROSS_A_CREST * GATHERS_ACROSS_A_CREST; gather++)
    {
        float2 across = float2(gather % GATHERS_ACROSS_A_CREST, gather / GATHERS_ACROSS_A_CREST) + 0.5;
        float4 held = lampward.GatherRed(exact, (corner + across * TEXELS_OF_A_GATHER_ACROSS) / size);

        nearest = max(nearest, max(max(held.x, held.y), max(held.z, held.w)));
    }

    crests[crest] = nearest;
}
