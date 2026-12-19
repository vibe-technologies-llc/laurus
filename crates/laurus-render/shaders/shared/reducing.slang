module reducing;

import shared.farness;

public static const uint A_SIDE = 16;

static const uint HALVINGS = 4;

[[vk::binding(1, 0)]] public RWStructuredBuffer<float> farthest;

groupshared float held[A_SIDE][A_SIDE];

public void keep(uint level, uint2 tile, float far)
{
    uint2 tiles = tilesOf(level);

    if (all(tile < tiles))
    {
        farthest[firstOf(level) + tile.y * tiles.x + tile.x] = far;
    }
}

public void reduced(uint level, uint2 group, uint2 thread, float far)
{
    held[thread.y][thread.x] = far;

    for (uint halving = 1; halving <= HALVINGS; halving++)
    {
        uint across = 1u << halving;
        uint apart = across >> 1;

        GroupMemoryBarrierWithGroupSync();

        if (all((thread & (across - 1)) == 0))
        {
            float least = min(
                min(held[thread.y][thread.x], held[thread.y][thread.x + apart]),
                min(held[thread.y + apart][thread.x], held[thread.y + apart][thread.x + apart]));

            held[thread.y][thread.x] = least;
            keep(level + halving, (group * A_SIDE + thread) >> halving, least);
        }
    }
}
