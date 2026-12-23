import shared.display;
import shared.grading;

static const uint ACROSS = 8;
static const uint THREADS = ACROSS * ACROSS;
static const float STEPS_OF_A_BYTE = 255.0;

struct Graining
{
    Display display;
    uint2 size;
    float grown;
};

[[vk::binding(0, 0)]] Texture2D<float4> mean;
[[vk::binding(1, 0)]] Texture2D<float4> meanBefore;
[[vk::binding(2, 0)]] Texture2D<float4> metered;
[[vk::binding(3, 0)]] RWTexture2D<float4> kept;
[[vk::binding(4, 0)]] RWTexture2D<float> grain;
[[vk::binding(5, 0)]] ConstantBuffer<Grade> grade;
[[vk::binding(6, 0)]] StructuredBuffer<uint> heap;
[[vk::push_constant]] Graining graining;

groupshared float squares[THREADS];
groupshared uint counted[THREADS];

float3 shownOf(float3 light, uint2 pixel)
{
    float3 exposed = light * metered[uint2(0, 0)].r;

    float2 at = (float2(pixel) + 0.5) / float2(graining.size);
    float3 led = graded(exposed, at, grade, heap);

    return signalled(developed(led, graining.display), graining.display, pixel) * STEPS_OF_A_BYTE;
}

[shader("compute")]
[numthreads(ACROSS, ACROSS, 1)]
void computeMain(
    uint3 thread : SV_DispatchThreadID,
    uint3 block : SV_GroupID,
    uint own : SV_GroupIndex)
{
    uint2 pixel = thread.xy;
    bool isInside = all(pixel < graining.size);

    squares[own] = 0.0;
    counted[own] = isInside ? 1 : 0;

    if (isInside)
    {
        float4 found = mean[pixel];
        float3 apart = shownOf(found.rgb, pixel) - shownOf(meanBefore[pixel].rgb, pixel);

        squares[own] = dot(apart, apart) / 3.0;
        kept[pixel] = found;
    }

    GroupMemoryBarrierWithGroupSync();

    if (own != 0)
    {
        return;
    }

    float together = 0.0;
    uint pixels = 0;

    for (uint one = 0; one < THREADS; one++)
    {
        together += squares[one];
        pixels += counted[one];
    }

    grain[block.xy] = graining.grown * sqrt(together / float(max(pixels, 1)));
}
