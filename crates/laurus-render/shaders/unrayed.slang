struct Unraying
{
    uint2 size;
};

static const uint TOTAL = 0;
static const uint MOST = 1;
static const uint PIXELS = 2;

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> counts;
[[vk::binding(1, 0)]] RWStructuredBuffer<uint> totals;
[[vk::push_constant]] Unraying unraying;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    if (any(thread.xy >= unraying.size))
    {
        return;
    }

    uint index = thread.y * unraying.size.x + thread.x;

    counts[index] = 0;

    if (index == TOTAL || index == MOST)
    {
        totals[index] = 0;
    }
    else if (index == PIXELS)
    {
        totals[index] = unraying.size.x * unraying.size.y;
    }
}
