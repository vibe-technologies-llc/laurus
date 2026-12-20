import shared.covering;

static const float LEFT_OF_THE_WORLD = 0.12;

[[vk::binding(0, 0)]] Texture2D<float4> under;
[[vk::binding(1, 0)]] Texture2D<float4> peeked;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    uint2 pixel = uint2(varying.position.xy);
    float4 shown = peeked[pixel];

    return float4(lerp(under[pixel].rgb * LEFT_OF_THE_WORLD, shown.rgb, shown.a), 1.0);
}
