module judged;

import shared.boxed;
import shared.slots;
import shared.tallied;

static const uint WORDS_GATHERED = 13;

[[vk::binding(1, 0)]] public StructuredBuffer<Boxed> boxes;
[[vk::binding(2, 0)]] StructuredBuffer<Detailed> details;
[[vk::binding(3, 0)]] public RWStructuredBuffer<uint> tally;
[[vk::binding(4, 0)]] RWStructuredBuffer<uint> listed;
[[vk::push_constant]] public Tallying tallying;

groupshared uint gathered[WORDS_GATHERED];

public struct Judged
{
    public bool isDrawn;
    public bool isSeen;
    public bool isOutside;
    public bool isHidden;
};

public struct Said
{
    public Verdict verdict;
    public uint2 seen;
    public uint outside;
    public uint hidden;
};

public void startsOver(uint thread)
{
    if (thread < WORDS_GATHERED)
    {
        gathered[thread] = 0;
    }

    GroupMemoryBarrierWithGroupSync();
}

void gathers(uint first, bool is, uint2 bit)
{
    uint2 bits = WaveActiveBitOr(is ? bit : uint2(0));

    if (WaveIsFirstLane())
    {
        InterlockedOr(gathered[first], bits.x);
        InterlockedOr(gathered[first + 1], bits.y);
    }
}

void counts(uint first, uint count)
{
    count = WaveActiveSum(count);

    if (WaveIsFirstLane())
    {
        InterlockedAdd(gathered[first], count);
    }
}

uint2 gatheredAt(uint first)
{
    return uint2(gathered[first], gathered[first + 1]);
}

void lists(uint when, uint look, uint detail, uint slot)
{
    uint times = look * tallying.details + detail;
    uint before;

    InterlockedAdd(tally[timesOf(tallying, when, times)], 1, before);

    if (when == LATE)
    {
        before += tally[timesOf(tallying, EARLY, times)];
    }

    listed[look * tallying.listed + details[detail].firstListed + before] = slot;
}

public Said said(uint when, Boxed boxed, Judged judged, uint group, uint thread)
{
    bool isASprig = (boxed.kind & IS_A_SPRIG) != 0;
    bool isCut = (boxed.kind & IS_CUT) != 0;
    bool isClustered = (boxed.kind & IS_CLUSTERED) != 0;
    bool isOneDraw = judged.isDrawn && !isASprig && !isClustered;
    uint2 bit = bitOf(thread);

    if (judged.isDrawn && isASprig)
    {
        uint slot = group % tallying.groups * SLOTS_OF_A_GROUP + thread;

        lists(when, group / tallying.groups, boxed.kind & DETAIL_OF_A_SPRIG, slot);
    }

    gathers(0, isOneDraw && !isCut, bit);
    gathers(2, isOneDraw && isCut, bit);
    gathers(4, judged.isDrawn && isASprig, bit);
    gathers(6, judged.isDrawn && isClustered, bit);
    gathers(8, judged.isSeen, bit);
    counts(10, judged.isOutside ? 1 : 0);
    counts(11, judged.isHidden ? 1 : 0);
    counts(12, judged.isDrawn ? boxed.pages() : 0);

    GroupMemoryBarrierWithGroupSync();

    Said said;

    said.verdict.solid = gatheredAt(0);
    said.verdict.cut = gatheredAt(2);
    said.verdict.sprigs = gatheredAt(4);
    said.verdict.clustered = gatheredAt(6);
    said.verdict.pages = gathered[12];
    said.seen = gatheredAt(8);
    said.outside = gathered[10];
    said.hidden = gathered[11];

    return said;
}

void adds(uint at, uint count)
{
    if (count > 0)
    {
        InterlockedAdd(tally[at], count);
    }
}

public void sumsUp(uint when, Verdict verdict, uint group)
{
    uint solid = bitsOf(verdict.solid);
    uint cut = bitsOf(verdict.cut);
    uint at = sumOf(tallying, when, group / GROUPS_OF_A_BLOCK);

    adds(countOf(when, false), solid);
    adds(countOf(when, true), cut);
    adds(at, solid);
    adds(at + 1, cut);
    adds(pagesOf(when), verdict.pages);
    adds(at + 2, verdict.pages);
}

public void tells(uint drawn, uint outside, uint hidden)
{
    adds(COUNTED_DRAWN, drawn);
    adds(COUNTED_OUTSIDE, outside);
    adds(COUNTED_HIDDEN, hidden);
}
