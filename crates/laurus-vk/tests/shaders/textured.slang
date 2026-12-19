struct Chosen
{
    uint texture;
    float level;
};

[[vk::binding(0, 0)]] SamplerState repeated;
[[vk::binding(1, 0)]] RWTexture2D<float4> shown;
[[vk::binding(0, 1)]] Texture2D<float4> textures[];
[[vk::push_constant]] Chosen chosen;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    shown[at.xy] = textures[NonUniformResourceIndex(chosen.texture)]
        .SampleLevel(repeated, (float2(at.xy) + 0.5) / 8.0, chosen.level);
}
