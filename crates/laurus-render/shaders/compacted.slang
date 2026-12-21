import shared.boxed;
import shared.looking;
import shared.slots;
import shared.strewing;
import shared.tallied;

[[vk::binding(0, 0)]] StructuredBuffer<Boxed> boxes;
[[vk::binding(1, 0)]] StructuredBuffer<Detailed> details;
[[vk::binding(2, 0)]] StructuredBuffer<Verdict> verdicts;
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> tally;
[[vk::binding(4, 0)]] RWStructuredBuffer<Drawn> drawn;
[[vk::push_constant]] Tallying tallying;

groupshared uint solidBefore;
groupshared uint cutBefore;

uint before(uint2 mask, uint thread)
{
    uint2 under = thread < 32
        ? uint2((1u << thread) - 1, 0)
        : uint2(0xffffffff, (1u << (thread - 32)) - 1);

    return bitsOf(mask & under);
}

uint2 drawnBefore(uint group, uint thread)
{
    uint block = group / GROUPS_OF_A_BLOCK;
    uint earlier = block * GROUPS_OF_A_BLOCK + thread;
    uint2 found = 0;

    for (uint sum = thread; sum < block; sum += SLOTS_OF_A_GROUP)
    {
        uint at = sumOf(tallying, tallying.asks, sum);

        found += uint2(tally[at], tally[at + 1]);
    }

    if (earlier < group)
    {
        Verdict verdict = verdicts[earlier];

        found += uint2(bitsOf(verdict.solid), bitsOf(verdict.cut));
    }

    return found;
}

void drawsPlacings(uint group, uint thread)
{
    Verdict verdict = verdicts[group];

    if (all((verdict.solid | verdict.cut) == 0))
    {
        return;
    }

    if (thread == 0)
    {
        solidBefore = 0;
        cutBefore = 0;
    }

    GroupMemoryBarrierWithGroupSync();

    uint2 found = WaveActiveSum(drawnBefore(group, thread));

    if (WaveIsFirstLane())
    {
        InterlockedAdd(solidBefore, found.x);
        InterlockedAdd(cutBefore, found.y);
    }

    GroupMemoryBarrierWithGroupSync();

    uint2 bit = bitOf(thread);
    bool isSolid = any((verdict.solid & bit) != 0);
    bool isCut = any((verdict.cut & bit) != 0);

    if (!isSolid && !isCut)
    {
        return;
    }

    uint look = group / tallying.groups;
    uint slot = group % tallying.groups * SLOTS_OF_A_GROUP + thread;
    uint at = isCut
        ? tallying.firstCut + cutBefore + before(verdict.cut, thread)
        : solidBefore + before(verdict.solid, thread);
    Boxed boxed = boxes[slot];
    Drawn draw = { boxed.indices, 1, boxed.firstIndex, 0, numberSeenBy(look, slot) };

    drawn[at] = draw;
}

void drawsSprigs(uint which)
{
    uint when = tallying.asks;
    uint times = tally[timesOf(tallying, when, which)];

    if (times == 0)
    {
        return;
    }

    uint look = which / tallying.details;
    Detailed detail = details[which % tallying.details];
    uint number = tallying.firstListed + look * tallying.listed + detail.firstListed;
    bool isCut = detail.isCut != 0;
    uint at;

    if (when == LATE)
    {
        number += tally[timesOf(tallying, EARLY, which)];
    }

    InterlockedAdd(tally[countOf(when, isCut)], 1, at);

    Drawn draw = { detail.indices, times, detail.firstIndex, 0, numberSeenBy(look, number) };

    drawn[isCut ? tallying.firstCut + at : at] = draw;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint group = numberOf(at);

    if (group < tallying.groupsOfAll())
    {
        drawsPlacings(group, thread);

        return;
    }

    uint which = (group - tallying.groupsOfAll()) * SLOTS_OF_A_GROUP + thread;

    if (which < tallying.detailsOfAll())
    {
        drawsSprigs(which);
    }
}
