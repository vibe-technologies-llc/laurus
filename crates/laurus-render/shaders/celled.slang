import shared.cells;
import shared.gleam;
import shared.slots;
import shared.viewed;

static const uint WORDS_AT_ONCE = 64;
static const uint MOST_WORDS = 128;
static const uint MOST_WORDS_OF_WORDS = 4;
static const float PIXELS_LET_PAST = 1.0;
static const float SHARE_LET_PAST = 1e-3;
static const float PAST_ALL = 1e30;

[[vk::binding(1, 0)]] StructuredBuffer<Gleam> gleams;
[[vk::binding(2, 0)]] RWStructuredBuffer<uint> cells;
[[vk::push_constant]] Celling celling;

groupshared uint wordsHeld[MOST_WORDS_OF_WORDS];

struct Cell
{
    bool isATile;
    float2 least;
    float2 most;
    float2 wide;
    float nearest;
    float farthest;

    static Cell ofTheTile(uint tile)
    {
        uint across = tilesOverTheFrame().x;
        float2 first = float2(tile % across, tile / across) * float(PIXELS_OF_A_CELL);
        float2 size = float2(frame.size);
        Cell cell = {};

        cell.isATile = true;
        cell.wide = float2(length(frame.rightward), length(frame.downward));
        cell.least = ((first - PIXELS_LET_PAST) / size * 2.0 - 1.0) * cell.wide;
        cell.most = ((first + float(PIXELS_OF_A_CELL) + PIXELS_LET_PAST) / size * 2.0 - 1.0) * cell.wide;

        return cell;
    }

    static Cell ofTheSlice(uint slice)
    {
        Cell cell = {};

        cell.nearest = slice == 0 ? -PAST_ALL : celling.beginsAt(slice) * (1.0 - SHARE_LET_PAST);
        cell.farthest = slice + 1 == SLICES ? PAST_ALL : celling.beginsAt(slice + 1) * (1.0 + SHARE_LET_PAST);

        return cell;
    }

    bool isReachedBy(float3 centre, float radius)
    {
        float ahead = dot(centre, frame.forward);

        if (!isATile)
        {
            return ahead + radius >= nearest && ahead - radius <= farthest;
        }

        float2 aside = float2(dot(centre, frame.rightward), dot(centre, frame.downward)) / wide;
        float2 past = (aside - least * ahead) * rsqrt(1.0 + least * least);
        float2 before = (most * ahead - aside) * rsqrt(1.0 + most * most);

        return ahead >= -radius && all(past >= -radius) && all(before >= -radius);
    }
};

struct Word
{
    uint held;
    uint near;
};

Word wordOf(Cell cell, uint number)
{
    uint first = number * LAMPS_OF_A_WORD;
    uint count = min(celling.lamps - first, LAMPS_OF_A_WORD);
    Word word = {};

    for (uint lamp = 0; lamp < count; lamp++)
    {
        Gleam gleam = gleams[first + lamp];
        bool isNear = cell.isReachedBy(gleam.nearby, gleam.radius * SHARE_OF_ITS_REACH_NEARBY);

        word.held |= cell.isReachedBy(gleam.centre, gleam.radius) ? 1u << lamp : 0u;
        word.near |= isNear ? 1u << lamp : 0u;
    }

    return word;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(at);
    uint tiles = tilesOfTheFrame();

    if (number >= tiles + SLICES)
    {
        return;
    }

    if (thread < MOST_WORDS_OF_WORDS)
    {
        wordsHeld[thread] = 0;
    }

    GroupMemoryBarrierWithGroupSync();

    Cell cell = number < tiles ? Cell.ofTheTile(number) : Cell.ofTheSlice(number - tiles);
    uint words = min(celling.words(), MOST_WORDS);

    for (uint word = thread; word < words; word += WORDS_AT_ONCE)
    {
        Word found = wordOf(cell, word);

        cells[celling.firstWordOf(number) + word] = found.held;
        cells[celling.firstWordOfTheNearOf(number) + word] = found.near;

        if (found.held != 0)
        {
            InterlockedOr(wordsHeld[word / WORDS_OF_A_WORD], 1u << (word % WORDS_OF_A_WORD));
        }
    }

    GroupMemoryBarrierWithGroupSync();

    if (thread < celling.wordsOfWords())
    {
        cells[celling.firstWordOfWordsOf(number) + thread] = wordsHeld[thread];
    }
}
