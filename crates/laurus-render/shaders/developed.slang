import shared.covering;
import shared.display;

[[vk::binding(0, 0)]] Texture2D<float4> working;
[[vk::binding(1, 0)]] Texture2D<float4> metered;
[[vk::push_constant]] Display display;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    float3 exposed = working[uint2(varying.position.xy)].rgb * metered[uint2(0, 0)].r;

    return float4(signalled(developed(exposed, display), display), 1.0);
}
