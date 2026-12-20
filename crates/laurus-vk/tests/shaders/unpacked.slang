struct Unpacked
{
    uint texture;
};

[[vk::binding(0, 0)]] RWTexture2D<float4> shown;
[[vk::binding(0, 1)]] Texture2D<float4> textures[];
[[vk::push_constant]] Unpacked unpacked;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    shown[at.xy] = textures[unpacked.texture].Load(int3(at.xy, 0));
}
