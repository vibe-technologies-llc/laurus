import shared.aperture;

struct Reaching
{
    uint2 from;
    uint2 to;
};

[[vk::binding(0, 0)]] Texture2D<float4> narrow;
[[vk::binding(1, 0)]] RWTexture2D<float> reach;
[[vk::push_constant]] Reaching reaching;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 tile = thread.xy;

    if (any(tile >= reaching.to))
    {
        return;
    }

    float most = 0.0;

    for (uint y = 0; y < HALF_PIXELS_OF_A_TILE; y++)
    {
        for (uint x = 0; x < HALF_PIXELS_OF_A_TILE; x++)
        {
            uint2 pixel = min(tile * HALF_PIXELS_OF_A_TILE + uint2(x, y), reaching.from - 1);

            most = max(most, -narrow[pixel].a);
        }
    }

    reach[tile] = most;
}
