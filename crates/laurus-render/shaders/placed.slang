import shared.boxed;
import shared.slots;
import shared.world;

struct Placing
{
    uint placings;
};

[[vk::binding(5, 0)]] StructuredBuffer<Instance> givenInstances;
[[vk::binding(6, 0)]] StructuredBuffer<Standing> givenStanding;
[[vk::binding(7, 0)]] StructuredBuffer<Boxed> givenBoxes;
[[vk::binding(8, 0)]] RWStructuredBuffer<Instance> allInstances;
[[vk::binding(9, 0)]] RWStructuredBuffer<Standing> allStanding;
[[vk::binding(10, 0)]] RWStructuredBuffer<Boxed> allBoxes;
[[vk::push_constant]] Placing placing;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint slot = numberOf(group) * SLOTS_OF_A_GROUP + thread;

    if (slot < placing.placings)
    {
        allInstances[slot] = givenInstances[slot];
        allStanding[slot] = givenStanding[slot];
        allBoxes[slot] = givenBoxes[slot];
    }
    else
    {
        allStanding[slot] = Standing.nothing();
        allBoxes[slot] = Boxed.nothing();
    }
}
