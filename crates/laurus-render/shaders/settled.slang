import generated.colour;

static const float SHARPNESS_OF_A_PIXEL = 2.29;
static const float LEAST_SHARE = 1e-6;

struct Settling
{
    uint2 traced;
    uint2 shown;
    float2 jitter;
    uint before;
};

[[vk::binding(0, 0)]] Texture2D<float4> light;
[[vk::binding(1, 0)]] Texture2D<float4> had;
[[vk::binding(2, 0)]] Texture2D<float> squaresBefore;
[[vk::binding(3, 0)]] RWTexture2D<float4> mean;
[[vk::binding(4, 0)]] RWTexture2D<float> squares;
[[vk::push_constant]] Settling settling;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= settling.shown))
    {
        return;
    }

    float4 before = settling.before == 0 ? float4(0.0) : had[pixel];
    float2 grown = float2(settling.shown) / float2(settling.traced);
    float2 at = (float2(pixel) + 0.5) / grown;
    int2 from = clamp(int2(floor(at + settling.jitter)), int2(0), int2(settling.traced) - 1);
    float2 off = (float2(from) + 0.5 - settling.jitter - at) * grown;
    float share = all(settling.shown == settling.traced)
        ? 1.0
        : max(exp(-SHARPNESS_OF_A_PIXEL * dot(off, off)), LEAST_SHARE);
    float together = before.a + share;

    float3 found = light[from].rgb;
    float bright = dot(found, WORKING_LUMINANCE);

    mean[pixel] = float4(lerp(before.rgb, found, share / together), together);
    squares[pixel] = lerp(
        settling.before == 0 ? 0.0 : squaresBefore[pixel],
        bright * bright,
        share / together);
}
