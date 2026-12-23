import shared.laidover;
import shared.overhead;
import shared.slots;
import shared.viewed;

public struct Dousing
{
    public float seconds;
};

public struct Exposed
{
    public float3 at;
    public uint thing;
    public uint isKnown;
    public uint rests;
};

static const float SECONDS_TO_BE_WET_OR_DRY = 8.0;
static const float SECONDS_TO_BE_SHAKEN_BARE = 1.0;
static const float SECONDS_TO_BE_SNOWED_IN = 20.0;
static const float SNOW_KEPT_BY_WHAT_MOVES = 0.2;
static const float ABOVE_ITS_FOOT = 0.3;

[[vk::binding(20, 0)]] StructuredBuffer<Exposed> exposed;
[[vk::binding(21, 0)]] RWStructuredBuffer<Opened> openedNow;
[[vk::push_constant]] Dousing dousing;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint place = numberOf(group) * SLOTS_OF_A_GROUP + thread;

    if (place >= THINGS_KNOWN)
    {
        return;
    }

    Exposed thing = exposed[place];

    Opened had = openedNow[place];
    Opened now;

    now.thing = thing.thing;
    now.open = 1.0;
    now.bears = 1.0;

    if (thing.thing != NO_THING)
    {
        float open = 1.0 - hiddenByWhatStands(thing.at + float3(0.0, ABOVE_ITS_FOOT, 0.0), float3(0.0, 1.0, 0.0));
        float most = dousing.seconds / SECONDS_TO_BE_WET_OR_DRY;

        now.open = thing.isKnown != 0 ? had.open + clamp(open - had.open, -most, most) : open;

        if (thing.isKnown != 0)
        {
            now.bears = thing.rests != 0
                ? min(had.bears + dousing.seconds / SECONDS_TO_BE_SNOWED_IN, 1.0)
                : max(had.bears - dousing.seconds / SECONDS_TO_BE_SHAKEN_BARE, SNOW_KEPT_BY_WHAT_MOVES);
        }
    }

    openedNow[place] = now;
}
