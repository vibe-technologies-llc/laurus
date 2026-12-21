import shared.covering;
import shared.display;

[[vk::binding(0, 0)]] Texture2D<float4> working;
[[vk::binding(1, 0)]] Texture2D<float4> metered;
[[vk::binding(2, 0)]] Texture2D<float4> glare;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] Texture2D<float4> bare;
[[vk::push_constant]] Display display;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    static const float ONLY_A_COLOUR = 1.5;
    static const float REVEALED = 0.5;

    uint2 pixel = uint2(varying.position.xy);
    float4 found = bare[pixel];

    if (found.a > REVEALED && found.a < ONLY_A_COLOUR)
    {
        return float4(encoded(found.rgb, display, pixel), 1.0);
    }

    float4 veil = glare.SampleLevel(smooth, varying.at, 0.0);
    float3 light = found.a > REVEALED
        ? found.rgb
        : lerp(working[pixel].rgb, veil.rgb, veil.a);
    float3 exposed = light * metered[uint2(0, 0)].r;

    return float4(signalled(developed(exposed, display), display, pixel), 1.0);
}
