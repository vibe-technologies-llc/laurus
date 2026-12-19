struct Blanking
{
    uint count;
};

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> tally;
[[vk::push_constant]] Blanking blanking;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x < blanking.count)
    {
        tally[at.x] = 0;
    }
}
