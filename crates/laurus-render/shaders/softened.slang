import shared.buffered;
import shared.viewed;

static const float KERNEL[3] = { 0.375, 0.25, 0.0625 };
static const float ALIKE = 12.0;
static const uint WIDEST_FOR_STRAIGHT_LIGHT = 2;

struct Softening
{
    uint step;
};

[[vk::binding(20, 0)]] Texture2D<float4> straight;
[[vk::binding(21, 0)]] Texture2D<float4> around;
[[vk::binding(22, 0)]] RWTexture2D<float4> straightNow;
[[vk::binding(23, 0)]] RWTexture2D<float4> aroundNow;
[[vk::push_constant]] Softening softening;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    int2 size;

    straight.GetDimensions(size.x, size.y);

    if (any(int2(thread.xy) >= size))
    {
        return;
    }

    float share = foggedShare(pixelWhoseFogIsMet(thread.xy));
    float3 straightSum = 0.0;
    float3 aroundSum = 0.0;
    float together = 0.0;

    for (int y = -2; y <= 2; y++)
    {
        for (int x = -2; x <= 2; x++)
        {
            int2 at = int2(thread.xy) + int2(x, y) * int(softening.step);

            if (any(at < 0) || any(at >= size))
            {
                continue;
            }

            float theirs = foggedShare(pixelWhoseFogIsMet(uint2(at)));
            float weight = KERNEL[abs(x)] * KERNEL[abs(y)]
                * (theirs > 0.0 ? exp(-ALIKE * abs(theirs - share)) : 0.0);

            straightSum += straight[at].rgb * weight;
            aroundSum += around[at].rgb * weight;
            together += weight;
        }
    }

    float each = 1.0 / max(together, 1e-6);

    straightNow[thread.xy] = softening.step <= WIDEST_FOR_STRAIGHT_LIGHT
        ? toTheNearestHalf(float4(straightSum * each, 1.0))
        : straight[thread.xy];
    aroundNow[thread.xy] = toTheNearestHalf(float4(aroundSum * each, 1.0));
}
