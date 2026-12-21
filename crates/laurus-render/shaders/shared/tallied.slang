module tallied;

import shared.slots;

public static const uint EARLY = 0;
public static const uint LATE = 1;

static const uint COUNTED_SOLID = 0;
static const uint COUNTED_CUT = 1;
static const uint COUNTS_OF_A_PASS = 2;
public static const uint COUNTED_DRAWN = 4;
public static const uint COUNTED_OUTSIDE = 5;
public static const uint COUNTED_HIDDEN = 6;
static const uint COUNTS = 8;

public struct Tallying
{
    public uint groups;
    public uint details;
    public uint firstCut;
    public uint firstListed;
    public uint asks;
    public uint looks;
    public uint listed;

    public uint groupsOfAll()
    {
        return groups * looks;
    }

    public uint detailsOfAll()
    {
        return details * looks;
    }
};

public struct Verdict
{
    public uint2 solid;
    public uint2 cut;
    public uint2 sprigs;

    public uint2 drawn()
    {
        return solid | cut | sprigs;
    }
};

public struct Detailed
{
    public uint firstIndex;
    public uint indices;
    public uint firstListed;
    public uint isCut;
};

public uint bitsOf(uint2 mask)
{
    return countbits(mask.x) + countbits(mask.y);
}

public uint2 bitOf(uint thread)
{
    return thread < 32 ? uint2(1u << thread, 0) : uint2(0, 1u << (thread - 32));
}

public uint blocksOf(Tallying tallying)
{
    return (tallying.groupsOfAll() + GROUPS_OF_A_BLOCK - 1) / GROUPS_OF_A_BLOCK;
}

public uint countOf(uint when, bool isCut)
{
    return when * COUNTS_OF_A_PASS + (isCut ? COUNTED_CUT : COUNTED_SOLID);
}

public uint sumOf(Tallying tallying, uint when, uint block)
{
    return COUNTS + (when * blocksOf(tallying) + block) * COUNTS_OF_A_PASS;
}

public uint timesOf(Tallying tallying, uint when, uint detail)
{
    return COUNTS + (blocksOf(tallying) * COUNTS_OF_A_PASS + detail) * 2 + when;
}
