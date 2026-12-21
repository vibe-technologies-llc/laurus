struct Raying
{
    uint2 size;
};

static const uint THREADS_ACROSS = 16;
static const uint THREADS_OF_A_GROUP = THREADS_ACROSS * THREADS_ACROSS;
static const uint TOTAL = 0;
static const uint MOST = 1;

[[vk::binding(0, 0)]] StructuredBuffer<uint> counts;
[[vk::binding(1, 0)]] RWStructuredBuffer<uint> totals;
[[vk::binding(2, 0)]] RWTexture2D<float4> heat;
[[vk::push_constant]] Raying raying;

groupshared uint sums[THREADS_OF_A_GROUP];
groupshared uint mosts[THREADS_OF_A_GROUP];

[shader("compute")]
[numthreads(THREADS_ACROSS, THREADS_ACROSS, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID, uint inGroup : SV_GroupIndex)
{
    bool isInside = all(thread.xy < raying.size);
    uint cast = isInside ? counts[thread.y * raying.size.x + thread.x] : 0;

    if (isInside)
    {
        heat[thread.xy] = float4(float(cast), 0.0, 0.0, 1.0);
    }

    sums[inGroup] = cast;
    mosts[inGroup] = cast;

    for (uint stride = THREADS_OF_A_GROUP / 2; stride > 0; stride /= 2)
    {
        GroupMemoryBarrierWithGroupSync();

        if (inGroup < stride)
        {
            sums[inGroup] += sums[inGroup + stride];
            mosts[inGroup] = max(mosts[inGroup], mosts[inGroup + stride]);
        }
    }

    if (inGroup == 0 && sums[0] > 0)
    {
        InterlockedAdd(totals[TOTAL], sums[0]);
        InterlockedMax(totals[MOST], mosts[0]);
    }
}
