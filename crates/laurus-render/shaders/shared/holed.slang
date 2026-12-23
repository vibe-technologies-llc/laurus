module holed;

import shared.chance;
import shared.viewed;
import shared.world;

public bool isAHole(uint2 pixel, uint which, float3 atAndAlpha, ByCode by, uint triangle)
{
    Chance chance = Chance.of(pixel, frame.index, which);
    float2 at = atAndAlpha.xy;
    Reach reach;

    reach.over = ddx(at);
    reach.under = ddy(at);
    reach.level = -1.0;

    Material material = materials[instances[which].material];

    if (CODES_CUT && isCutByCode(material))
    {
        return alphaSeenByCode(which, by, triangle) <= chance.one();
    }

    material.colour.a *= atAndAlpha.z;

    return isCutAway(material, at, reach, chance.one());
}
