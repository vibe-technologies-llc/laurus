import shared.buffered;
import shared.scattering;

static const float KERNEL[3] = { 0.375, 0.25, 0.0625 };
static const float ALIKE = 12.0;
static const uint WIDEST_OVER_THE_EDGES_OF_SHAFTS = 2;
static const float APART_AS_AN_EDGE = 0.1;

struct Softening
{
    uint step;
};

[[vk::binding(20, 0)]] Texture2D<float4> straight;
[[vk::binding(21, 0)]] Texture2D<float4> around;
[[vk::binding(22, 0)]] RWTexture2D<float4> straightNow;
[[vk::binding(23, 0)]] RWTexture2D<float4> aroundNow;
[[vk::binding(24, 0)]] Texture2D<float> fogShare;
[[vk::push_constant]] Softening softening;

float asBright(float own, float theirs)
{
    float apart = abs(own - theirs) / max((own + theirs) * APART_AS_AN_EDGE, 1e-9);

    return softening.step <= WIDEST_OVER_THE_EDGES_OF_SHAFTS ? 1.0 : exp(-apart * apart);
}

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

    float share = fogShare[thread.xy];
    float own = luminance(straight[thread.xy].rgb);
    float straightTogether = 0.0;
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

            float theirs = fogShare[at];
            float weight = KERNEL[abs(x)] * KERNEL[abs(y)]
                * (theirs > 0.0 ? exp(-ALIKE * abs(theirs - share)) : 0.0);

            float3 shines = straight[at].rgb;
            float straightWeight = weight * asBright(own, luminance(shines));

            straightSum += shines * straightWeight;
            straightTogether += straightWeight;
            aroundSum += around[at].rgb * weight;
            together += weight;
        }
    }

    straightNow[thread.xy] = toTheNearestHalf(float4(straightSum / max(straightTogether, 1e-6), 1.0));
    aroundNow[thread.xy] = toTheNearestHalf(float4(aroundSum / max(together, 1e-6), 1.0));
}
