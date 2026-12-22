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
[[vk::binding(5, 0)]] RWStructuredBuffer<Task> tasks;
[[vk::binding(6, 0)]] RWStructuredBuffer<Dispatched> dispatched;
[[vk::push_constant]] Tallying tallying;

groupshared uint solidBefore;
groupshared uint cutBefore;
groupshared uint pagesBefore;
groupshared uint pagesOfEach[SLOTS_OF_A_GROUP];

uint3 drawnBefore(uint group, uint thread)
{
    uint block = group / GROUPS_OF_A_BLOCK;
    uint earlier = block * GROUPS_OF_A_BLOCK + thread;
    uint3 found = 0;

    for (uint sum = thread; sum < block; sum += SLOTS_OF_A_GROUP)
    {
        uint at = sumOf(tallying, tallying.asks, sum);

        found += uint3(tally[at], tally[at + 1], tally[at + 2]);
    }

    if (earlier < group)
    {
        Verdict verdict = verdicts[earlier];

        found += uint3(bitsOf(verdict.solid), bitsOf(verdict.cut), verdict.pages);
    }

    return found;
}

uint pagesListedEarlier()
{
    return tallying.asks == LATE ? tally[pagesOf(EARLY)] : 0;
}

void listsPages(uint2 clustered, uint thread, Boxed boxed, uint number)
{
    uint at = pagesBefore + pagesListedEarlier();

    for (uint earlier = 0; earlier < thread; earlier++)
    {
        at += any((clustered & bitOf(earlier)) != 0) ? pagesOfEach[earlier] : 0;
    }

    uint kind = (boxed.kind & IS_CUT) != 0 ? PAGE_OF_WHAT_IS_CUT : 0;

    for (uint page = 0; page < boxed.pages(); page++)
    {
        Task task = { number, page | kind };

        tasks[at + page] = task;
    }
}

void saysHowManyPages()
{
    uint pages = pagesListedEarlier() + tally[pagesOf(tallying.asks)];
    Dispatched groups = {
        min(pages, GROUPS_ACROSS),
        (pages + GROUPS_ACROSS - 1) / GROUPS_ACROSS,
        1,
        pages };

    dispatched[0] = groups;
}

void drawsPlacings(uint group, uint thread)
{
    Verdict verdict = verdicts[group];

    if (all((verdict.solid | verdict.cut | verdict.clustered) == 0))
    {
        return;
    }

    if (thread == 0)
    {
        solidBefore = 0;
        cutBefore = 0;
        pagesBefore = 0;
    }

    GroupMemoryBarrierWithGroupSync();

    uint3 found = WaveActiveSum(drawnBefore(group, thread));

    if (WaveIsFirstLane())
    {
        InterlockedAdd(solidBefore, found.x);
        InterlockedAdd(cutBefore, found.y);
        InterlockedAdd(pagesBefore, found.z);
    }

    uint look = group / tallying.groups;
    uint slot = group % tallying.groups * SLOTS_OF_A_GROUP + thread;
    Boxed boxed = boxes[slot];

    pagesOfEach[thread] = boxed.pages();

    GroupMemoryBarrierWithGroupSync();

    uint2 bit = bitOf(thread);
    bool isSolid = any((verdict.solid & bit) != 0);
    bool isCut = any((verdict.cut & bit) != 0);

    if (any((verdict.clustered & bit) != 0))
    {
        listsPages(verdict.clustered, thread, boxed, numberSeenBy(look, slot));

        return;
    }

    if (!isSolid && !isCut)
    {
        return;
    }

    uint at = isCut
        ? tallying.firstCut + cutBefore + bitsBefore(verdict.cut, thread)
        : solidBefore + bitsBefore(verdict.solid, thread);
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

    if (group == 0 && thread == 0)
    {
        saysHowManyPages();
    }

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
