import shared.aperture;

static const float LEAST_APART = 0.75;
static const float SHARE_APART = 0.5;

struct Evening
{
    uint2 size;
    Aperture aperture;
};

[[vk::binding(0, 0)]] Texture2D<float4> narrow;
[[vk::binding(1, 0)]] Texture2D<float> wide;
[[vk::binding(2, 0)]] RWTexture2D<float4> even;
[[vk::push_constant]] Evening evening;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= evening.size))
    {
        return;
    }

    float4 own = narrow[pixel];
    float blur = own.a;
    int about = (blur < 0.0
        ? apartOver(wide[pixel / HALF_PIXELS_OF_A_TILE])
        : apartBehind(evening.aperture)) / 2;

    if (about == 0)
    {
        even[pixel] = own;

        return;
    }

    float apart = max(LEAST_APART, abs(blur) * SHARE_APART);
    float3 sum = 0.0;
    float together = 0.0;

    for (int y = -about; y <= about; y++)
    {
        for (int x = -about; x <= about; x++)
        {
            int2 at = clamp(int2(pixel) + int2(x, y), int2(0), int2(evening.size) - 1);
            float4 found = narrow[at];

            if (abs(found.a - blur) <= apart)
            {
                sum += found.rgb;
                together += 1.0;
            }
        }
    }

    even[pixel] = float4(sum / together, blur);
}
