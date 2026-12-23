import shared.fog;
import shared.gleam;
import shared.lighting;
import shared.slots;
import shared.stain;

static const uint THREADS_ACROSS = 8;
static const uint GROUPS_ACROSS_A_TILE = 4;
static const uint GROUPS_OF_A_TILE = GROUPS_ACROSS_A_TILE * GROUPS_ACROSS_A_TILE;

[[vk::binding(27, 0)]] StructuredBuffer<Tile> tiles;
[[vk::binding(28, 0)]] StructuredBuffer<Side> sides;
[[vk::binding(30, 0)]] Texture2D<float> lampward;

[shader("compute")]
[numthreads(THREADS_ACROSS * THREADS_ACROSS, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(group);
    uint count;
    uint stride;

    tiles.GetDimensions(count, stride);

    if (number >= count * GROUPS_OF_A_TILE)
    {
        return;
    }

    Tile tile = tiles[number / GROUPS_OF_A_TILE];
    Side side = sides[tile.side];
    uint part = number % GROUPS_OF_A_TILE;
    uint2 texel = tile.corner / uint(TEXELS_OF_A_STAIN)
        + uint2(part % GROUPS_ACROSS_A_TILE, part / GROUPS_ACROSS_A_TILE) * THREADS_ACROSS
        + uint2(thread % THREADS_ACROSS, thread / THREADS_ACROSS);
    float2 middle = (float2(texel) + 0.5) * TEXELS_OF_A_STAIN;
    float2 clip = (middle - side.corner) / side.across * 2.0 - 1.0;
    float3 toward = side.toward + (side.right * clip.x + side.up * clip.y) * side.spread;
    float slant = length(toward);
    float held = farthestOf(lampward, middle);
    float far = held > 0.0 ? side.nearest / held * slant : WITHOUT_END;
    Stained found = stainedAlong(side.seenFrom, toward / slant, side.nearest * slant, far);

    stained[texel] = float4(
        found.passed,
        found.last > 0.0 ? side.nearest * slant / found.first : PAST_NO_PANE);
}
