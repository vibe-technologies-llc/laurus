public struct Ranking
{
    public uint span;
    public uint turn;
};

static const uint THREADS = 128;
static const uint BLOCK = 2048;
static const uint PAIRS_OF_A_THREAD = BLOCK / 2 / THREADS;
public static const uint WHOLE_BLOCKS = 0;
public static const uint FOLDED = 1;
public static const uint SPREAD = 2;
public static const uint WITHIN_BLOCKS = 3;

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> line;
[[vk::push_constant]] Ranking ranking;

groupshared uint block[BLOCK];

uint2 foldedPair(uint pair, uint span)
{
    uint half = span / 2;
    uint first = pair / half * span;
    uint along = pair % half;

    return uint2(first + along, first + span - 1 - along);
}

uint2 spreadPair(uint pair, uint span)
{
    uint half = span / 2;
    uint one = pair / half * span + pair % half;

    return uint2(one, one + half);
}

void putInOrder(uint2 pair)
{
    uint one = block[pair.x];
    uint other = block[pair.y];

    if (one > other)
    {
        block[pair.x] = other;
        block[pair.y] = one;
    }
}

void inOrderFar(uint2 pair)
{
    uint one = line[pair.x];
    uint other = line[pair.y];

    if (one > other)
    {
        line[pair.x] = other;
        line[pair.y] = one;
    }
}

void spreadWithin(uint thread, uint from)
{
    for (uint span = from; span > 1; span /= 2)
    {
        for (uint turn = 0; turn < PAIRS_OF_A_THREAD; turn++)
        {
            putInOrder(spreadPair(turn * THREADS + thread, span));
        }

        GroupMemoryBarrierWithGroupSync();
    }
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint first = at.x * BLOCK;

    if (ranking.turn == FOLDED || ranking.turn == SPREAD)
    {
        for (uint turn = 0; turn < PAIRS_OF_A_THREAD; turn++)
        {
            uint pair = first / 2 + turn * THREADS + thread;

            inOrderFar(ranking.turn == FOLDED ? foldedPair(pair, ranking.span) : spreadPair(pair, ranking.span));
        }

        return;
    }

    for (uint one = thread; one < BLOCK; one += THREADS)
    {
        block[one] = line[first + one];
    }

    GroupMemoryBarrierWithGroupSync();

    if (ranking.turn == WHOLE_BLOCKS)
    {
        for (uint span = 2; span <= BLOCK; span *= 2)
        {
            for (uint turn = 0; turn < PAIRS_OF_A_THREAD; turn++)
            {
                putInOrder(foldedPair(turn * THREADS + thread, span));
            }

            GroupMemoryBarrierWithGroupSync();
            spreadWithin(thread, span / 2);
        }
    }
    else
    {
        spreadWithin(thread, BLOCK);
    }

    for (uint one = thread; one < BLOCK; one += THREADS)
    {
        line[first + one] = block[one];
    }
}
