struct Adding
{
    uint count;
    uint by;
};

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> sums;
[[vk::push_constant]] Adding adding;

[shader("compute")]
[numthreads(16, 1, 1)]
void addMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x < adding.count)
    {
        sums[at.x] += adding.by;
    }
}

[shader("compute")]
[numthreads(16, 1, 1)]
void startMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x < adding.count)
    {
        sums[at.x] = adding.by;
    }
}
