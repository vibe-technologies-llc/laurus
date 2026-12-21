module judged;

import shared.boxed;
import shared.slots;
import shared.tallied;
import shared.viewed;

static const uint WORDS_GATHERED = 10;
static const float PIXELS_LET_PAST = 1.0;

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

public struct Spanned
{
    public float4 centre;
    public float4 over[3];

    public static Spanned of(Boxed boxed, float4x4 clipFromWorld)
    {
        float3x4 rows = boxed.worldFromBox;
        Spanned spanned;

        spanned.centre = mul(clipFromWorld, float4(rows[0].w, rows[1].w, rows[2].w, 1.0));

        for (uint axis = 0; axis < 3; axis++)
        {
            spanned.over[axis] = mul(
                clipFromWorld,
                float4(rows[0][axis], rows[1][axis], rows[2][axis], 0.0));
        }

        return spanned;
    }

    public float nearest()
    {
        return centre.w - abs(over[0].w) - abs(over[1].w) - abs(over[2].w);
    }

    public bool reaches(float4 plane)
    {
        float most = dot(centre, plane);

        for (uint axis = 0; axis < 3; axis++)
        {
            most += abs(dot(over[axis], plane));
        }

        return most >= 0.0;
    }

    public bool isInView(uint2 size)
    {
        float2 wide = 1.0 + 2.0 * PIXELS_LET_PAST / float2(size);

        return reaches(float4(0.0, 0.0, -1.0, 1.0))
            && reaches(float4(1.0, 0.0, 0.0, wide.x))
            && reaches(float4(-1.0, 0.0, 0.0, wide.x))
            && reaches(float4(0.0, 1.0, 0.0, wide.y))
            && reaches(float4(0.0, -1.0, 0.0, wide.y));
    }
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

void counts(uint first, bool is)
{
    uint count = WaveActiveCountBits(is);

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
    uint2 bit = bitOf(thread);

    if (judged.isDrawn && isASprig)
    {
        uint slot = group % tallying.groups * SLOTS_OF_A_GROUP + thread;

        lists(when, group / tallying.groups, boxed.kind & DETAIL_OF_A_SPRIG, slot);
    }

    gathers(0, judged.isDrawn && !isASprig && !isCut, bit);
    gathers(2, judged.isDrawn && !isASprig && isCut, bit);
    gathers(4, judged.isDrawn && isASprig, bit);
    gathers(6, judged.isSeen, bit);
    counts(8, judged.isOutside);
    counts(9, judged.isHidden);

    GroupMemoryBarrierWithGroupSync();

    Said said;

    said.verdict.solid = gatheredAt(0);
    said.verdict.cut = gatheredAt(2);
    said.verdict.sprigs = gatheredAt(4);
    said.seen = gatheredAt(6);
    said.outside = gathered[8];
    said.hidden = gathered[9];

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
}

public void tells(uint drawn, uint outside, uint hidden)
{
    adds(COUNTED_DRAWN, drawn);
    adds(COUNTED_OUTSIDE, outside);
    adds(COUNTED_HIDDEN, hidden);
}
