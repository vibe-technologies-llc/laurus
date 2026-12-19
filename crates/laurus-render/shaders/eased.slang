import generated.colour;

static const int REACH = 2;
static const float ERROR_TO_EASE_FROM = 0.08;
static const float ERROR_TO_EASE_BY = 0.02;

struct Easing
{
    uint2 size;
    float share;
};

[[vk::binding(0, 0)]] Texture2D<float4> resolved;
[[vk::binding(1, 0)]] Texture2D<float4> mean;
[[vk::binding(2, 0)]] Texture2D<float> squares;
[[vk::binding(3, 0)]] RWTexture2D<float4> eased;
[[vk::push_constant]] Easing easing;

float errorAround(uint2 pixel)
{
    float variance = 0.0;
    float bright = 0.0;

    for (int y = -REACH; y <= REACH; y++)
    {
        for (int x = -REACH; x <= REACH; x++)
        {
            int2 at = clamp(int2(pixel) + int2(x, y), int2(0), int2(easing.size) - 1);
            float4 found = mean[at];
            float own = dot(found.rgb, WORKING_LUMINANCE);

            variance += max(squares[at] - own * own, 0.0) / max(found.a, 1.0);
            bright += own;
        }
    }

    float pixels = float((2 * REACH + 1) * (2 * REACH + 1));

    return sqrt(variance * pixels) / max(bright, 1e-9);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= easing.size))
    {
        return;
    }

    float3 shown = resolved[pixel].rgb;

    if (easing.share > 0.0)
    {
        float settled = smoothstep(ERROR_TO_EASE_FROM, ERROR_TO_EASE_BY, errorAround(pixel));

        shown = lerp(shown, mean[pixel].rgb, easing.share * settled);
    }

    eased[pixel] = float4(shown, 1.0);
}
