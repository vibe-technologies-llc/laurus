static const float TENT[4] = { 0.125, 0.375, 0.375, 0.125 };

struct Halving
{
    uint2 from;
    uint2 to;
};

[[vk::binding(0, 0)]] Texture2D<float4> finer;
[[vk::binding(1, 0)]] RWTexture2D<float4> coarser;
[[vk::push_constant]] Halving halving;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= halving.to))
    {
        return;
    }

    float3 sum = 0.0;

    for (int y = 0; y < 4; y++)
    {
        for (int x = 0; x < 4; x++)
        {
            int2 at = clamp(int2(pixel) * 2 + int2(x, y) - 1, int2(0), int2(halving.from) - 1);

            sum += finer[at].rgb * (TENT[x] * TENT[y]);
        }
    }

    coarser[pixel] = float4(sum, 1.0);
}
