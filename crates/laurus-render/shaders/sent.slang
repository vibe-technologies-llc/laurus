import shared.berthed;
import shared.slots;

struct Change
{
    Berth berth;
    uint slot;
    uint was;
};

struct Sending
{
    uint changes;
};

static const uint STOOD_NOWHERE = 1;
static const uint STOOD_IN_ANOTHER_SHAPE = 2;

[[vk::binding(0, 0)]] StructuredBuffer<Change> changes;
[[vk::binding(1, 0)]] RWStructuredBuffer<Berth> berths;
[[vk::binding(2, 0)]] RWStructuredBuffer<Stand> stoodBefore;
[[vk::push_constant]] Sending sending;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(group) * SLOTS_OF_A_GROUP + thread;

    if (number >= sending.changes)
    {
        return;
    }

    Change change = changes[number];

    if (change.was == STOOD_NOWHERE)
    {
        stoodBefore[number] = change.berth.stands;
    }
    else
    {
        stoodBefore[number] = berths[change.slot].stands;

        if (change.was == STOOD_IN_ANOTHER_SHAPE)
        {
            stoodBefore[number].corners = change.berth.stands.corners;
        }
    }

    berths[change.slot] = change.berth;
}
