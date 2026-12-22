module behind;

import shared.farness;
import shared.spanned;
import shared.viewed;

static const uint CORNERS_OF_A_BOX = 8;
static const uint TILES_A_BOX_SPANS = 2;
static const float PIXELS_AROUND = 0.5;
static const float NO_NEARER_THAN = 1.01;
static const float NEARER_BY = 1.0001;

uint levelFor(uint2 first, uint2 last)
{
    uint pixels = max(last.x - first.x, last.y - first.y) + 1;
    uint tiles = (pixels + TILES_A_BOX_SPANS * PIXELS_OF_A_TILE - 1) / (TILES_A_BOX_SPANS * PIXELS_OF_A_TILE);

    return tiles <= 1 ? 0 : min(firstbithigh(tiles - 1) + 1, LEVELS - 1);
}

public bool isBehind(Spanned spanned, StructuredBuffer<float> farthest)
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
