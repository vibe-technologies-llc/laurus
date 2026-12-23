import shared.covering;
import shared.display;
import shared.grading;

struct Likening
{
    Display display;
    uint2 from;
    uint2 to;
};

[[vk::binding(0, 0)]] Texture2D<float4> working;
[[vk::binding(1, 0)]] Texture2D<float4> metered;
[[vk::binding(2, 0)]] Texture2D<float4> glare;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] ConstantBuffer<Grade> grade;
[[vk::binding(5, 0)]] StructuredBuffer<uint> heap;
[[vk::push_constant]] Likening likening;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    uint2 pixel = uint2(varying.position.xy);
    uint2 begins = pixel * likening.from / likening.to;
    uint2 ends = max((pixel + 1) * likening.from / likening.to, begins + 1);
    float4 veil = glare.SampleLevel(smooth, varying.at, 0.0);
    float exposure = metered[uint2(0, 0)].r;
    float3 sum = 0.0;

    for (uint y = begins.y; y < ends.y; y++)
    {
        for (uint x = begins.x; x < ends.x; x++)
        {
            float3 light = lerp(working[uint2(x, y)].rgb, veil.rgb, veil.a);

            float2 at = (float2(x, y) + 0.5) / float2(likening.from);
            float3 led = graded(light * exposure, at, grade, heap);

            sum += developed(led, likening.display);
        }
    }

    uint2 across = ends - begins;

    return float4(signalled(sum / float(across.x * across.y), likening.display, pixel), 1.0);
}
