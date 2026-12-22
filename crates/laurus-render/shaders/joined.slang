import shared.clusters;
import shared.looking;
import shared.slots;
import shared.strewing;
import shared.tallied;
import shared.viewed;
import shared.world;

[[vk::binding(5, 0)]] StructuredBuffer<Task> tasks;
[[vk::binding(6, 0)]] StructuredBuffer<Dispatched> dispatched;
[[vk::binding(7, 0)]] StructuredBuffer<Taken> taken;
[[vk::binding(8, 0)]] RWStructuredBuffer<uint> tally;
[[vk::binding(9, 0)]] RWStructuredBuffer<Drawn> drawn;
[[vk::push_constant]] Parting parting;

groupshared uint joinedBefore;

struct Run
{
    uint first;
    uint past;
};

bool isOfTheCut(Task task)
{
    return (task.page & PAGE_OF_WHAT_IS_CUT) != 0;
}

bool isTaken(uint2 mask, uint number)
{
    return number < CLUSTERS_OF_A_PAGE && any((mask & bitOf(number)) != 0);
}

bool isRoomFor(bool isCut)
{
    return tally[parting.joinedAt(isCut)] <= parting.roomFor(isCut);
}

uint firstOf(bool isCut)
{
    return (isCut ? parting.firstCut : 0) + tally[parting.aloneAt(isCut)];
}

uint runsBefore(uint group, uint thread, bool isCut)
{
    uint block = group / GROUPS_OF_A_BLOCK;
    uint earlier = block * GROUPS_OF_A_BLOCK + thread;
    uint found = 0;

    for (uint pile = thread; pile < block; pile += SLOTS_OF_A_GROUP)
    {
        found += tally[parting.pileOf(pile) + (isCut ? 1 : 0)];
    }

    if (earlier < group && isOfTheCut(tasks[earlier]) == isCut)
    {
        found += bitsOf(startsOfTheRuns(taken[earlier].drawn));
    }

    return found;
}

void draws(uint at, Task task, Run run, Clusters clusters, Instance instance)
{
    Cluster last = clusters.cluster(heap, run.past - 1);
    uint first = clusters.firstTriangleOf(heap, run.first);
    uint triangles = last.firstTriangle + last.triangles - first;
    Drawn draw = { triangles * 3, 1, instance.indices + first * 3, first, task.number };

    drawn[at] = draw;
}

void drawsNothing(uint at)
{
    Drawn draw = { 0, 0, 0, 0, 0 };

    drawn[at] = draw;
}

void drawsTheFinest(uint group, Task task, Clusters clusters, Instance instance, bool isCut)
{
    uint first = (task.page & ~PAGE_OF_WHAT_IS_CUT) * CLUSTERS_OF_A_PAGE;
    uint past = first;

    for (uint number = first; number < min(first + CLUSTERS_OF_A_PAGE, clusters.count); number++)
    {
        past += clusters.cluster(heap, number).level == 0 ? 1 : 0;
    }

    if (isOfTheCut(task) != isCut || past == first)
    {
        drawsNothing(firstOf(isCut) + group);

        return;
    }

    Run run = { first, past };

    draws(firstOf(isCut) + group, task, run, clusters, instance);
}

void saysHowManyAreDrawn(bool isCut)
{
    uint joined = isRoomFor(isCut) ? tally[parting.joinedAt(isCut)] : dispatched[0].pages;

    tally[countOf(parting.when, isCut)] = tally[parting.aloneAt(isCut)] + joined;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint group = numberOf(at);

    if (group >= dispatched[0].pages)
    {
        return;
    }

    if (group == 0 && thread == 0)
    {
        saysHowManyAreDrawn(false);
        saysHowManyAreDrawn(true);
    }

    Task task = tasks[group];
    Instance instance = instances[whatIsDrawnBy(task.number)];
    Clusters clusters = Clusters.read(heap, instance.clusters);

    if (thread == 0)
    {
        joinedBefore = 0;

        if (!isRoomFor(false))
        {
            drawsTheFinest(group, task, clusters, instance, false);
        }

        if (!isRoomFor(true))
        {
            drawsTheFinest(group, task, clusters, instance, true);
        }
    }

    bool isCut = isOfTheCut(task);
    uint2 mask = taken[group].drawn;

    if (all(mask == 0) || !isRoomFor(isCut))
    {
        return;
    }

    GroupMemoryBarrierWithGroupSync();

    uint before = WaveActiveSum(runsBefore(group, thread, isCut));

    if (WaveIsFirstLane())
    {
        InterlockedAdd(joinedBefore, before);
    }

    GroupMemoryBarrierWithGroupSync();

    uint2 starts = startsOfTheRuns(mask);

    if (!isTaken(starts, thread))
    {
        return;
    }

    uint past = thread + 1;

    while (isTaken(mask, past))
    {
        past += 1;
    }

    uint first = (task.page & ~PAGE_OF_WHAT_IS_CUT) * CLUSTERS_OF_A_PAGE;
    Run run = { first + thread, first + past };

    draws(
        firstOf(isCut) + joinedBefore + bitsBefore(starts, thread),
        task,
        run,
        clusters,
        instance);
}
