struct Growth
{
    float4 by;
};

[[vk::binding(0, 0)]] RWTexture2D<float4> grown;
[[vk::binding(1, 0)]] ConstantBuffer<Growth> growth;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    grown[at.xy] = grown[at.xy] + growth.by;
}
