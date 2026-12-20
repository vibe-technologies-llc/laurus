import shared.berthed;
import shared.boxed;
import shared.slots;
import shared.world;

struct Placing
{
    int3 cell;
    float3 within;
    int3 cellBefore;
    float3 withinBefore;
    uint slots;
    uint slotsBefore;
    uint index;
};

[[vk::binding(5, 0)]] StructuredBuffer<Berth> berths;
[[vk::binding(6, 0)]] StructuredBuffer<Stand> stoodBefore;
[[vk::binding(7, 0)]] RWStructuredBuffer<Instance> allInstances;
[[vk::binding(8, 0)]] RWStructuredBuffer<Standing> allStanding;
[[vk::binding(9, 0)]] RWStructuredBuffer<Boxed> allBoxes;
[[vk::push_constant]] Placing placing;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint slot = numberOf(group) * SLOTS_OF_A_GROUP + thread;

    if (slot >= placing.slots || berths[slot].indices == 0)
    {
        allStanding[slot] = Standing.nothing();
        allBoxes[slot] = Boxed.nothing();

        return;
    }

    Berth berth = berths[slot];
    Stand stood = berth.stands;

    if (berth.changedAt == placing.index)
    {
        stood = stoodBefore[berth.change];
    }

    float3x4 rows = berth.stands.seenFrom(placing.cell, placing.within);
    Instance instance;

    instance.worldFromGrid = rows;
    instance.worldFromGridBefore = stood.seenFrom(placing.cellBefore, placing.withinBefore);
    instance.corners = berth.stands.corners;
    instance.cornersBefore = stood.corners;
    instance.indices = berth.firstIndex;
    instance.material = berth.material;
    instance.firstLight = berth.firstLight;
    instance.boughs = berth.boughs;
    instance.slotAmongTheBoughs = berth.slotAmongTheBoughs;
    instance.beside = berth.beside;
    instance.stillness = berth.stillness;

    bool isCut = (materials[berth.material].flags & (CUT_BELOW | CUT_BY_CHANCE)) != 0;
    Boxed boxed;

    boxed.worldFromBox = boxedIn(rows, berth.boxCentre, berth.boxHalves);
    boxed.firstIndex = berth.firstIndex;
    boxed.indices = berth.indices;
    boxed.kind = isCut ? IS_CUT : 0;
    boxed.slotBefore = slot < placing.slotsBefore ? slot : STOOD_NOWHERE;

    allInstances[slot] = instance;
    allStanding[slot] = Standing.of(rows, slot, berth.bottom, berth.stillness);
    allBoxes[slot] = boxed;
}
