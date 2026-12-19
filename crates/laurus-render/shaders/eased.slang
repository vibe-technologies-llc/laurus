struct Easing
{
    uint2 size;
    float share;
};

[[vk::binding(0, 0)]] Texture2D<float4> resolved;
[[vk::binding(1, 0)]] Texture2D<float4> mean;
[[vk::binding(2, 0)]] RWTexture2D<float4> eased;
[[vk::push_constant]] Easing easing;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= easing.size))
    {
        return;
    }

    eased[pixel] = float4(lerp(resolved[pixel].rgb, mean[pixel].rgb, easing.share), 1.0);
}
