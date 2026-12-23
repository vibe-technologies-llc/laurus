import shared.chance;
import shared.coursing;
import shared.flights;
import shared.puffs;
import shared.shape;
import shared.slots;
import shared.viewed;
import shared.wafting;

public struct Effecting
{
    public uint firstEmitter;
    public uint emitters;
    public uint firstPuff;
    public uint puffs;
    public float nearest;
};

static const uint MOST_EMITTERS_HALVED = 9;

[[vk::push_constant]] Effecting effecting;

uint emitterOf(uint number)
{
    uint first = effecting.firstEmitter;
    uint past = effecting.firstEmitter + effecting.emitters;

    for (uint halved = 0; halved < MOST_EMITTERS_HALVED && past - first > 1; halved++)
    {
        uint middle = (first + past) / 2;

        if (emitters[middle].firstPuff <= number)
        {
            first = middle;
        }
        else
        {
            past = middle;
        }
    }

    return first;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint own = numberOf(at) * SLOTS_OF_A_GROUP + thread;

    if (own >= effecting.puffs)
    {
        return;
    }

    uint number = effecting.firstPuff + own;
    uint which = emitterOf(number);
    Emitted emitter = emitters[which];
    Drifted drifted;

    if (!driftedOne(emitter.course, number - emitter.firstPuff, drifted) || drifted.from.ago >= drifted.life)
    {
        Puff none = {};

        none.emitter = which;
        puffs[number] = none;
        line[number] = DEAD;

        return;
    }

    Shown shown = shownFlying(drifted.emitter, drifted.from, drifted.life);

    line[number] = puffFrom(
        drifted.looking(drifted.from.ago / drifted.life),
        which,
        number,
        shown,
        drifted.life,
        drifted.smaller,
        drifted.turned + drifted.spin * drifted.from.ago,
        effecting.nearest);
}
