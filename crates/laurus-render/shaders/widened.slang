import shared.aperture;

struct Widening
{
    uint2 size;
    uint tiles;
};

[[vk::binding(0, 0)]] Texture2D<float> reach;
[[vk::binding(1, 0)]] RWTexture2D<float> wide;
[[vk::push_constant]] Widening widening;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 tile = thread.xy;

    if (any(tile >= widening.size))
    {
        return;
    }

    float most = reach[tile];
    int about = int(widening.tiles);

    for (int y = -about; y <= about; y++)
    {
        for (int x = -about; x <= about; x++)
        {
            int2 at = int2(tile) + int2(x, y);

            if (any(at < 0) || any(at >= int2(widening.size)))
            {
                continue;
            }

            float2 gap = float2(max(abs(int2(x, y)) - 1, 0)) * float(HALF_PIXELS_OF_A_TILE);
            float near = reach[at];

            most = max(most, near >= length(gap) ? near : 0.0);
        }
    }

    wide[tile] = most;
}
