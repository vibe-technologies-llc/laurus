struct Asked
{
    uint texture;
    uint edges;
    uint across;
    uint down;
    float begins;
    float each;
};

static const uint WAYS_A_TEXTURE_IS_READ = 18;

[[vk::binding(0, 0)]] RWTexture2D<float4> shown;
[[vk::binding(0, 1)]] Texture2D<float4> textures[];
[[vk::binding(1, 1)]] SamplerState samplers[WAYS_A_TEXTURE_IS_READ];
[[vk::push_constant]] Asked asked;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x >= asked.across || at.y >= asked.down)
    {
        return;
    }

    shown[at.xy] = textures[NonUniformResourceIndex(asked.texture)].SampleLevel(
        samplers[NonUniformResourceIndex(asked.edges)],
        asked.begins + (float2(at.xy) + 0.5) * asked.each,
        0.0);
}
