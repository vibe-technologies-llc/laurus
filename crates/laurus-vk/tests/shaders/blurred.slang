[[vk::binding(0, 0)]] Texture2D<float4> sharp;
[[vk::binding(1, 0)]] SamplerState smooth;

struct Varying
{
    float4 position : SV_Position;
    float2 at : TEXCOORD0;
};

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    Varying varying;

    varying.at = float2((index << 1) & 2, index & 2);
    varying.position = float4(varying.at * 2.0 - 1.0, 0.0, 1.0);

    return varying;
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    return sharp.Sample(smooth, varying.at);
}
