[[vk::binding(0, 0)]] Texture2D<float4> aroundBefore;
[[vk::binding(1, 0)]] Texture2D<float4> aheadBefore;
[[vk::binding(2, 0)]] Texture2D<float2> farBefore;
[[vk::binding(3, 0)]] RWTexture2D<float4> around;
[[vk::binding(4, 0)]] RWTexture2D<float4> ahead;
[[vk::binding(5, 0)]] RWTexture2D<float2> far;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 at = thread.xy;

    around[at] = aroundBefore[at];
    ahead[at] = aheadBefore[at];

    for (uint one = 0; one < 4; one++)
    {
        uint2 deep = at * 2 + uint2(one & 1, one >> 1);

        far[deep] = farBefore[deep];
    }
}
