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
public static const uint CLUSTERS_DRAWN = 7;
public static const uint CLUSTERS_OUTSIDE = 8;
public static const uint CLUSTERS_HIDDEN = 9;
public static const uint TRIANGLES_OF_THE_CLUSTERS = 10;
static const uint COUNTED_PAGES = 11;
static const uint COUNTS = 13;
static const uint SUMS_OF_A_BLOCK = 3;
static const uint WORDS_BEFORE_THE_PILES = 4;
static const uint WORDS_OF_A_PILE = 2;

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
    public uint2 clustered;
    public uint pages;

    public uint2 drawn()
    {
        return solid | cut | sprigs | clustered;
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

public uint pagesOf(uint when)
{
    return COUNTED_PAGES + when;
}

public uint sumOf(Tallying tallying, uint when, uint block)
{
    return COUNTS + (when * blocksOf(tallying) + block) * SUMS_OF_A_BLOCK;
}

public uint timesOf(Tallying tallying, uint when, uint detail)
{
    return COUNTS + (blocksOf(tallying) * SUMS_OF_A_BLOCK + detail) * 2 + when;
}

public struct Parting
{
    public uint asks;
    public uint when;
    public uint piles;
    public uint firstOfTheSolid;
    public uint firstOfTheCut;
    public uint roomForTheSolid;
    public uint roomForTheCut;
    public float aMetreAway;
    public float anywhere;

    public uint joinedAt(bool isCut)
    {
        return piles + (isCut ? 1 : 0);
    }

    public uint countAt(bool isCut)
    {
        return piles + 2 + (isCut ? 1 : 0);
    }

    public uint pileOf(uint block)
    {
        return piles + WORDS_BEFORE_THE_PILES + block * WORDS_OF_A_PILE;
    }

    public uint firstOf(bool isCut)
    {
        return isCut ? firstOfTheCut : firstOfTheSolid;
    }

    public uint roomFor(bool isCut)
    {
        return isCut ? roomForTheCut : roomForTheSolid;
    }
};

public struct Task
{
    public uint number;
    public uint page;
};

public struct Taken
{
    public uint2 drawn;
    public uint2 left;
};

public static const uint PAGE_OF_WHAT_IS_CUT = 0x80000000;

public struct Dispatched
{
    public uint across;
    public uint down;
    public uint deep;
    public uint pages;
};

public uint2 startsOfTheRuns(uint2 mask)
{
    return mask & ~uint2(mask.x << 1, mask.y << 1 | mask.x >> 31);
}

public uint bitsBefore(uint2 mask, uint thread)
{
    uint2 under = thread < 32
        ? uint2((1u << thread) - 1, 0)
        : uint2(0xffffffff, (1u << (thread - 32)) - 1);

    return bitsOf(mask & under);
}
