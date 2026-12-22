import shared.asked;
import shared.behind;
import shared.boxed;
import shared.clusters;
import shared.looking;
import shared.slots;
import shared.spanned;
import shared.tallied;
import shared.viewed;
import shared.world;

static const uint WORDS_GATHERED = 7;

[[vk::binding(5, 0)]] StructuredBuffer<Task> tasks;
[[vk::binding(6, 0)]] StructuredBuffer<Dispatched> dispatched;
[[vk::binding(7, 0)]] StructuredBuffer<Looking> looking;
[[vk::binding(8, 0)]] StructuredBuffer<float> farthest;
[[vk::binding(9, 0)]] RWStructuredBuffer<uint> tally;
[[vk::binding(10, 0)]] RWStructuredBuffer<Taken> taken;
[[vk::binding(11, 0)]] StructuredBuffer<Taken> earlier;
[[vk::push_constant]] Parting parting;

groupshared uint gathered[WORDS_GATHERED];

struct Judged
{
    bool isDrawn;
    bool isLeft;
    bool isOutside;
    bool isHidden;
};

Fineness finenessOf(uint look)
{
    Fineness fineness;

    fineness.from = 0.0;
    fineness.aMetreAway = parting.aMetreAway;
    fineness.anywhere = parting.anywhere;

    if (parting.asks == FOR_WHAT_LAMPS_LOOK_AT)
    {
        fineness.from = looking[look].from;
        fineness.aMetreAway = looking[look].aMetreAway;
    }

    return fineness;
}

bool wasBehind(Instance instance, Cluster cluster)
{
    Boxed boxed = Boxed.nothing();

    boxed.worldFromBox = boxedIn(instance.worldFromGridBefore, cluster.centre, cluster.halves);

    Spanned spanned = Spanned.of(boxed, frame.clipFromWorldBefore);

    return spanned.isInView(frame.size) && isBehind(spanned, farthest);
}

Judged judgedOf(Instance instance, Cluster cluster, uint look)
{
    Boxed boxed = Boxed.nothing();

    boxed.worldFromBox = boxedIn(instance.worldFromGrid, cluster.centre, cluster.halves);

    Judged judged = {};

    if (parting.asks == FOR_EVERYTHING)
    {
        judged.isDrawn = true;

        return judged;
    }

    if (parting.asks == FOR_WHAT_LAMPS_LOOK_AT)
    {
        judged.isDrawn = Spanned.of(boxed, looking[look].clipFromWorld).isLookedAt(looking[look]);
        judged.isOutside = !judged.isDrawn;

        return judged;
    }

    Spanned spanned = Spanned.of(boxed, frame.clipFromWorld);

    judged.isOutside = !spanned.isInView(frame.size);
    judged.isHidden = !judged.isOutside
        && parting.asks == FOR_WHAT_IS_NOT_HIDDEN
        && isBehind(spanned, farthest);
    judged.isLeft = !judged.isOutside
        && parting.asks == FOR_WHAT_WAS_NOT_HIDDEN
        && wasBehind(instance, cluster);
    judged.isDrawn = !judged.isOutside && !judged.isHidden && !judged.isLeft;

    return judged;
}

void adds(uint at, uint count)
{
    if (count > 0)
    {
        InterlockedAdd(tally[at], count);
    }
}

void gathers(uint2 bits, uint2 left, uint3 counted)
{
    bits = WaveActiveBitOr(bits);
    left = WaveActiveBitOr(left);
    counted = WaveActiveSum(counted);

    if (WaveIsFirstLane())
    {
        InterlockedOr(gathered[0], bits.x);
        InterlockedOr(gathered[1], bits.y);
        InterlockedAdd(gathered[2], counted.x);
        InterlockedAdd(gathered[3], counted.y);
        InterlockedAdd(gathered[4], counted.z);
        InterlockedOr(gathered[5], left.x);
        InterlockedOr(gathered[6], left.y);
    }
}

bool wasListedEarlier(uint group)
{
    return parting.when == LATE && group < tally[pagesOf(EARLY)];
}

bool isTakenFrom(
    Clusters clusters,
    uint page,
    Cluster cluster,
    Instance instance,
    uint look)
{
    Stance stance = Stance.by(instance.worldFromGrid);
    Fineness fineness = finenessOf(look);

    return clusters.mayTakeFrom(heap, page, stance, fineness)
        && clusters.isInTheCut(heap, cluster, stance, fineness);
}

void judges(uint group, Task task, uint thread)
{
    Instance instance = instances[whatIsDrawnBy(task.number)];
    uint look = lookOf(task.number);
    uint page = task.page & ~PAGE_OF_WHAT_IS_CUT;
    Clusters clusters = Clusters.read(heap, instance.clusters);
    uint number = page * CLUSTERS_OF_A_PAGE + thread;

    if (number >= clusters.count)
    {
        return;
    }

    Cluster cluster = clusters.cluster(heap, number);
    bool isTaken = wasListedEarlier(group)
        ? any((earlier[group].left & bitOf(thread)) != 0)
        : isTakenFrom(clusters, page, cluster, instance, look);

    if (!isTaken)
    {
        return;
    }

    Judged judged = judgedOf(instance, cluster, look);

    gathers(
        judged.isDrawn ? bitOf(thread) : uint2(0),
        judged.isLeft ? bitOf(thread) : uint2(0),
        uint3(
            judged.isDrawn ? cluster.triangles : 0,
            judged.isOutside ? 1 : 0,
            judged.isHidden ? 1 : 0));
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

    if (thread < WORDS_GATHERED)
    {
        gathered[thread] = 0;
    }

    GroupMemoryBarrierWithGroupSync();

    Task task = tasks[group];
    bool isCut = (task.page & PAGE_OF_WHAT_IS_CUT) != 0;

    judges(group, task, thread);

    GroupMemoryBarrierWithGroupSync();

    if (thread != 0)
    {
        return;
    }

    uint2 drawn = uint2(gathered[0], gathered[1]);
    uint runs = bitsOf(startsOfTheRuns(drawn));

    if (group == 0)
    {
        tally[parting.aloneAt(false)] = tally[countOf(parting.when, false)];
        tally[parting.aloneAt(true)] = tally[countOf(parting.when, true)];
    }

    taken[group].drawn = drawn;
    taken[group].left = uint2(gathered[5], gathered[6]);
    adds(parting.joinedAt(isCut), runs);
    adds(parting.pileOf(group / GROUPS_OF_A_BLOCK) + (isCut ? 1 : 0), runs);
    adds(CLUSTERS_DRAWN, bitsOf(drawn));
    adds(TRIANGLES_OF_THE_CLUSTERS, gathered[2]);
    adds(CLUSTERS_OUTSIDE, gathered[3]);
    adds(CLUSTERS_HIDDEN, gathered[4]);
}
