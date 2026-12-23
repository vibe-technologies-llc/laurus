static const float LEAST_APART = 1.0;
static const float SHARE_APART = 0.25;

struct Narrowing
{
    uint2 from;
    uint2 to;
};

[[vk::binding(0, 0)]] Texture2D<float4> focused;
[[vk::binding(1, 0)]] RWTexture2D<float4> narrow;
[[vk::push_constant]] Narrowing narrowing;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= narrowing.to))
    {
        return;
    }

    float4 found[4];
    float front = 1e9;

    for (uint one = 0; one < 4; one++)
    {
        found[one] = focused[min(pixel * 2 + uint2(one & 1, one >> 1), narrowing.from - 1)];
        front = min(front, found[one].a);
    }

    float apart = max(LEAST_APART, abs(front) * SHARE_APART);
    float3 sum = 0.0;
    float spread = 0.0;
    float alike = 0.0;

    for (uint one = 0; one < 4; one++)
    {
        if (found[one].a - front <= apart)
        {
            sum += found[one].rgb;
            spread += found[one].a;
            alike += 1.0;
        }
    }

    narrow[pixel] = float4(sum / alike, spread / alike * 0.5);
}
