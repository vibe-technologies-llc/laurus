module paned;

import shared.scattering;
import shared.shape;
import shared.viewed;

static const float LEAST_CHANCE_OF_A_WAY = 0.25;

public float chanceToScatter(float4 shares)
{
    float scatters = luminance(shares.rgb);

    if (shares.a <= 0.0)
    {
        return 1.0;
    }

    return scatters <= 0.0
        ? 0.0
        : clamp(scatters / (scatters + shares.a), LEAST_CHANCE_OF_A_WAY, 1.0 - LEAST_CHANCE_OF_A_WAY);
}

public float3 freshOnThePanes(uint2 pixel, float4 shares, float4 scattered, float4 mirrored)
{
    if (!isTheOneOfFour(pixel))
    {
        return 0.0;
    }

    float scatters = chanceToScatter(shares);
    float3 light = scattered.a >= 0.0
        ? shares.rgb * scattered.rgb / scatters
        : (mirrored.a >= 0.0 ? shares.a * mirrored.rgb / (1.0 - scatters) : float3(0.0));

    return light * PIXELS_TO_THE_ONE_OF_FOUR;
}
