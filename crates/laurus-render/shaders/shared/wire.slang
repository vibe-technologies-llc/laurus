module wire;

import shared.buffered;
import shared.viewed;
import shared.world;

static const int PIXELS_ACROSS_A_WIRE = 2;
static const float PIXELS_BEYOND_A_WIRE = 6.0;
static const uint WAYS_THAT_LEAVE_A_WIRE = 6;

bool isBeyond(int2 pixel, float far)
{
    if (any(pixel < 0) || any(pixel >= int2(frame.size)))
    {
        return false;
    }

    float theirs = away[pixel];

    return theirs <= 0.0 || theirs > far;
}

bool isALeaf(int2 pixel)
{
    Surface surface;

    surface.transmitsAs(diffuse[pixel].a);

    return surface.letsThrough > 0.0;
}

public bool isOfAWire(int2 pixel)
{
    if (away[pixel] <= 0.0 || isALeaf(pixel))
    {
        return false;
    }

    float far = away[pixel] * (1.0 + PIXELS_BEYOND_A_WIRE * frame.angleOfAPixel);
    uint leaves = 0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 aside = int2(x, y) * PIXELS_ACROSS_A_WIRE;

            leaves += isBeyond(pixel + aside, far) ? 1 : 0;
        }
    }

    return leaves >= WAYS_THAT_LEAVE_A_WIRE;
}
