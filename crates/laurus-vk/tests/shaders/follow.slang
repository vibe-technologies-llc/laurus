struct Step
{
    float4 by;
};

[[vk::binding(0, 0)]] Texture2D<float4> before;
[[vk::binding(1, 0)]] RWTexture2D<float4> after;
[[vk::push_constant]] Step step;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    after[at.xy] = before[at.xy] + step.by;
}
