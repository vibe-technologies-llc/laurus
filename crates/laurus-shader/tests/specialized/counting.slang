[vk::constant_id(0)] const bool COUNTS = false;

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> counted;

[shader("compute")]
[numthreads(8, 4, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    if (COUNTS)
    {
        counted[at.x] += 1;
    }
}
