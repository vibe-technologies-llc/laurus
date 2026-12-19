import shared.viewed;

[[vk::binding(1, 0)]] Texture2D<float> away;
[[vk::binding(2, 0)]] Texture2D<float4> motion;
[[vk::binding(3, 0)]] RWTexture2D<float> depth;
[[vk::binding(4, 0)]] RWTexture2D<float2> moved;

struct Handing
{
    float nearest;
};

[[vk::push_constant]] Handing handing;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float far = away[pixel];

    depth[pixel] = far > 0.0 ? saturate(handing.nearest / far) : 0.0;
    moved[pixel] = motion[pixel].xy;
}
