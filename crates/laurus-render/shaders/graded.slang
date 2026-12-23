import shared.covering;
import shared.display;
import shared.grading;

[[vk::binding(0, 0)]] Texture2D<float4> working;
[[vk::binding(1, 0)]] Texture2D<float4> metered;
[[vk::binding(2, 0)]] Texture2D<float4> glare;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] ConstantBuffer<Grade> grade;
[[vk::binding(5, 0)]] StructuredBuffer<uint> heap;
[[vk::push_constant]] Display display;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    float4 veil = glare.SampleLevel(smooth, varying.at, 0.0);
    float3 light = lerp(working[uint2(varying.position.xy)].rgb, veil.rgb, veil.a);
    float3 exposed = light * metered[uint2(0, 0)].r;

    uint2 pixel = uint2(varying.position.xy);
    float3 led = graded(exposed, varying.at, grade, heap);
    float3 shown = grained(developed(led, display), display, pixel);

    return float4(signalled(shown, display, pixel), 1.0);
}
