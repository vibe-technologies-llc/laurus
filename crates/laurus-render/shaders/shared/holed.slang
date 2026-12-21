module holed;

import shared.chance;
import shared.viewed;
import shared.world;

public bool isAHole(uint2 pixel, uint which, float3 atAndAlpha)
{
    Chance chance = Chance.of(pixel, frame.index, which);
    float2 at = atAndAlpha.xy;
    Reach reach;

    reach.over = ddx(at);
    reach.under = ddy(at);
    reach.level = -1.0;

    Material material = materials[instances[which].material];

    material.colour.a *= atAndAlpha.z;

    return isCutAway(material, at, reach, chance.one());
}
