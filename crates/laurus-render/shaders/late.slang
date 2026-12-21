import shared.boxed;
import shared.farness;
import shared.judged;
import shared.slots;
import shared.tallied;
import shared.viewed;

static const uint CORNERS_OF_A_BOX = 8;
static const uint TILES_A_BOX_SPANS = 2;
static const float PIXELS_AROUND = 0.5;
static const float NO_NEARER_THAN = 1.01;
static const float NEARER_BY = 1.0001;

[[vk::binding(5, 0)]] StructuredBuffer<Verdict> earlier;
[[vk::binding(6, 0)]] RWStructuredBuffer<Verdict> verdicts;
[[vk::binding(7, 0)]] StructuredBuffer<float> farthest;
[[vk::binding(8, 0)]] RWStructuredBuffer<uint> seen;

uint levelFor(uint2 first, uint2 last)
{
    uint pixels = max(last.x - first.x, last.y - first.y) + 1;
    uint tiles = (pixels + TILES_A_BOX_SPANS * PIXELS_OF_A_TILE - 1) / (TILES_A_BOX_SPANS * PIXELS_OF_A_TILE);

    return tiles <= 1 ? 0 : min(firstbithigh(tiles - 1) + 1, LEVELS - 1);
}

bool isHidden(Spanned spanned)
{
    float nearest = spanned.nearest();
    float plane = spanned.centre.z;

    if (nearest <= plane * NO_NEARER_THAN)
    {
        return false;
    }

    float2 least = 1.0e9;
    float2 most = -1.0e9;

    for (uint corner = 0; corner < CORNERS_OF_A_BOX; corner++)
    {
        float4 at = spanned.centre
            + spanned.over[0] * ((corner & 1) != 0 ? 1.0 : -1.0)
            + spanned.over[1] * ((corner & 2) != 0 ? 1.0 : -1.0)
            + spanned.over[2] * ((corner & 4) != 0 ? 1.0 : -1.0);

        least = min(least, at.xy / at.w);
        most = max(most, at.xy / at.w);
    }

    float2 size = float2(frame.size);
    float2 end = size - 1.0;
    uint2 first = uint2(clamp((least * 0.5 + 0.5) * size - PIXELS_AROUND, 0.0, end));
    uint2 last = uint2(clamp((most * 0.5 + 0.5) * size + PIXELS_AROUND, 0.0, end));
    uint level = levelFor(first, last);
    uint across = PIXELS_OF_A_TILE << level;
    uint start = firstOf(level);
    uint tiles = tilesOf(level).x;
    float depth = plane / nearest * NEARER_BY;

    for (uint down = first.y / across; down <= last.y / across; down++)
    {
        for (uint along = first.x / across; along <= last.x / across; along++)
        {
            if (farthest[start + down * tiles + along] <= depth)
            {
                return false;
            }
        }
    }

    return true;
}

Judged judgedOf(Boxed boxed, bool wasDrawn)
{
    Judged judged = {};

    if (!boxed.isThere())
    {
        return judged;
    }

    Spanned spanned = Spanned.of(boxed, frame.clipFromWorld);

    judged.isOutside = !spanned.isInView(frame.size);

    if (judged.isOutside)
    {
        return judged;
    }

    judged.isSeen = !isHidden(spanned);
    judged.isDrawn = judged.isSeen && !wasDrawn;
    judged.isHidden = !judged.isSeen && !wasDrawn;

    return judged;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint group = numberOf(at);

    if (group >= tallying.groups)
    {
        return;
    }

    startsOver(thread);

    uint2 drawnBefore = earlier[group].drawn();
    Boxed boxed = boxes[group * SLOTS_OF_A_GROUP + thread];
    Judged judged = judgedOf(boxed, any((drawnBefore & bitOf(thread)) != 0));
    Said said = said(LATE, boxed, judged, group, thread);

    if (thread != 0)
    {
        return;
    }

    verdicts[group] = said.verdict;
    seen[group * 2] = said.seen.x;
    seen[group * 2 + 1] = said.seen.y;
    sumsUp(LATE, said.verdict, group);
    tells(bitsOf(drawnBefore) + bitsOf(said.verdict.drawn()), said.outside, said.hidden);
}
