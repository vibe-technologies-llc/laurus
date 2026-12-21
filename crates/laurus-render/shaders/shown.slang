import shared.covering;
import shared.display;

[[vk::binding(0, 0)]] Texture2D<float4> working;
[[vk::push_constant]] Display display;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    uint2 pixel = uint2(varying.position.xy);

    return float4(encoded(working[pixel].rgb, display, pixel), 1.0);
}
