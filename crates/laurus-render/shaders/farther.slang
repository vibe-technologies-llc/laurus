import shared.farness;
import shared.reducing;

static const uint AS_FAR_AS_IS_KNOWN = 4;

[shader("compute")]
[numthreads(A_SIDE, A_SIDE, 1)]
void computeMain(uint3 group : SV_GroupID, uint3 thread : SV_GroupThreadID)
{
    uint2 tile = group.xy * A_SIDE + thread.xy;
    uint2 tiles = tilesOf(AS_FAR_AS_IS_KNOWN);
    float far = all(tile < tiles)
        ? farthest[firstOf(AS_FAR_AS_IS_KNOWN) + tile.y * tiles.x + tile.x]
        : PAST_THE_PICTURE;

    reduced(AS_FAR_AS_IS_KNOWN, group.xy, thread.xy, far);
}
