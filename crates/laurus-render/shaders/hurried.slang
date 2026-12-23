import shared.smear;

static const uint THREADS_ALONG = 16;
static const uint PIXELS_OF_A_THREAD = PIXELS_OF_A_TILE / THREADS_ALONG;
static const uint BITS_OF_A_PLACE = 10;
static const float STEPS_OF_A_PIXEL = 64.0;

struct Hurrying
{
    uint2 from;
};

[[vk::binding(0, 0)]] Texture2D<float4> strode;
[[vk::binding(1, 0)]] RWTexture2D<float2> hurried;
[[vk::push_constant]] Hurrying hurrying;

groupshared uint longest;

uint2 pixelAt(uint2 tile, uint place)
{
    uint2 within = uint2(place % PIXELS_OF_A_TILE, place / PIXELS_OF_A_TILE);

    return min(tile * PIXELS_OF_A_TILE + within, hurrying.from - 1);
}

[shader("compute")]
[numthreads(THREADS_ALONG, THREADS_ALONG, 1)]
void computeMain(uint3 group : SV_GroupID, uint3 within : SV_GroupThreadID, uint index : SV_GroupIndex)
{
    if (index == 0)
    {
        longest = 0;
    }

    GroupMemoryBarrierWithGroupSync();

    uint most = 0;

    for (uint one = 0; one < PIXELS_OF_A_THREAD * PIXELS_OF_A_THREAD; one++)
    {
        uint2 aside = uint2(one % PIXELS_OF_A_THREAD, one / PIXELS_OF_A_THREAD);
        uint2 at = within.xy * PIXELS_OF_A_THREAD + aside;
        uint place = at.y * PIXELS_OF_A_TILE + at.x;
        uint long = uint(length(strode[pixelAt(group.xy, place)].xy) * STEPS_OF_A_PIXEL);

        most = max(most, long << BITS_OF_A_PLACE | place);
    }

    InterlockedMax(longest, most);
    GroupMemoryBarrierWithGroupSync();

    if (index == 0)
    {
        uint place = longest & (1 << BITS_OF_A_PLACE) - 1;

        hurried[group.xy] = strode[pixelAt(group.xy, place)].xy;
    }
}
