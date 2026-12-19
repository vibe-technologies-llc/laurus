struct Settling
{
    uint2 size;
    uint before;
};

[[vk::binding(0, 0)]] Texture2D<float4> light;
[[vk::binding(1, 0)]] Texture2D<float4> had;
[[vk::binding(2, 0)]] RWTexture2D<float4> mean;
[[vk::push_constant]] Settling settling;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= settling.size))
    {
        return;
    }

    float3 found = light[pixel].rgb;
    float share = 1.0 / float(settling.before + 1);

    mean[pixel] = float4(settling.before == 0 ? found : lerp(had[pixel].rgb, found, share), 1.0);
}
