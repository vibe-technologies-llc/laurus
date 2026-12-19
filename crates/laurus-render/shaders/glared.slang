struct Glaring
{
    uint2 size;
    float wider;
    float scattered;
};

[[vk::binding(0, 0)]] Texture2D<float4> narrow;
[[vk::binding(1, 0)]] Texture2D<float4> wide;
[[vk::binding(2, 0)]] SamplerState smooth;
[[vk::binding(3, 0)]] RWTexture2D<float4> glare;
[[vk::push_constant]] Glaring glaring;

float3 softened(float2 at, float2 texel)
{
    static const float TENT[3] = { 0.25, 0.5, 0.25 };

    float3 sum = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            sum += wide.SampleLevel(smooth, at + float2(x, y) * texel, 0.0).rgb
                * (TENT[x + 1] * TENT[y + 1]);
        }
    }

    return sum;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= glaring.size))
    {
        return;
    }

    float2 at = (float2(pixel) + 0.5) / float2(glaring.size);
    float3 spread = softened(at, 2.0 / float2(glaring.size));

    glare[pixel] = float4(lerp(narrow[pixel].rgb, spread, glaring.wider), glaring.scattered);
}
