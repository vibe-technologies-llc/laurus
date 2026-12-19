module farness;

import shared.viewed;

public static const uint LEVELS = 9;
public static const uint PIXELS_OF_A_TILE = 4;
public static const float PAST_THE_PICTURE = 2.0;

public uint2 tilesOf(uint level)
{
    uint across = PIXELS_OF_A_TILE << level;

    return (frame.size + across - 1) / across;
}

public uint firstOf(uint level)
{
    uint first = 0;

    for (uint finer = 0; finer < level; finer++)
    {
        uint2 tiles = tilesOf(finer);

        first += tiles.x * tiles.y;
    }

    return first;
}
