module filled;

import shared.buffered;
import shared.world;

[[vk::binding(19, 0)]] Texture2D<uint2> seen;

public uint instanceSeenAt(uint2 pixel)
{
    return seen[pixel].x - 1;
}

public Surface filledSurfaceAt(uint2 pixel, float3 place)
{
    Surface surface = surfaceAt(pixel, place);

    if (surface.solid)
    {
        surface.absorbed = materials[instances[instanceSeenAt(pixel)].material].absorbed;
    }

    return surface;
}
