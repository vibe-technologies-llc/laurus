import shared.berthed;
import shared.slots;

struct Resettling
{
    uint slots;
};

[[vk::binding(0, 0)]] StructuredBuffer<Berth> had;
[[vk::binding(1, 0)]] RWStructuredBuffer<Berth> berths;
[[vk::push_constant]] Resettling resettling;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint slot = numberOf(group) * SLOTS_OF_A_GROUP + thread;

    if (slot < resettling.slots)
    {
        berths[slot] = had[slot];
    }
}
