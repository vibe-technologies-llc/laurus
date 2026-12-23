[[vk::binding(0, 0)]] Texture2D<float4> aroundBefore;
[[vk::binding(1, 0)]] Texture2D<float4> aheadBefore;
[[vk::binding(2, 0)]] Texture2D<float2> farBefore;
[[vk::binding(3, 0)]] RWTexture2D<float4> around;
[[vk::binding(4, 0)]] RWTexture2D<float4> ahead;
[[vk::binding(5, 0)]] RWTexture2D<float2> far;
[[vk::binding(6, 0)]] StructuredBuffer<uint> wallsBefore;
[[vk::binding(7, 0)]] RWStructuredBuffer<uint> walls;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 at = thread.xy;
    uint2 size;

    aroundBefore.GetDimensions(size.x, size.y);

    around[at] = aroundBefore[at];
    ahead[at] = aheadBefore[at];

    for (uint one = 0; one < 4; one++)
    {
        uint2 deep = at * 2 + uint2(one & 1, one >> 1);
        uint wall = (at.y * size.x + at.x) * 4 + one;

        far[deep] = farBefore[deep];
        walls[wall] = wallsBefore[wall];
    }
}
