import shared.covering;

struct Screened
{
    float2 covers;
    uint slot;
    uint isThere;
};

[[vk::binding(0, 0)]] SamplerState smooth;
[[vk::binding(0, 1)]] Texture2D<float4> textures[];
[[vk::push_constant]] Screened screened;

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    float2 within = (varying.at - 0.5) / screened.covers + 0.5;
    bool isInside = all(within >= 0.0) && all(within <= 1.0);

    if (screened.isThere == 0 || !isInside)
    {
        return float4(0.0, 0.0, 0.0, 1.0);
    }

    float3 light = textures[NonUniformResourceIndex(screened.slot)].SampleLevel(smooth, within, 0.0).rgb;

    return float4(max(light, 0.0), 1.0);
}
