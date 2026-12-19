module dome;

import shared.shape;

public static const uint LAYERS_OF_THE_SKIES = 8;
public static const uint WAYS_AROUND_THE_HAZE = 32;
public static const uint SLICES_OF_THE_HAZE = 32;
public static const uint ROWS_ALOFT = 4;
public static const float KILOMETRES_OF_HAZE = 400.0;
public static const float KILOMETRES_UP = 40.0;
public static const float AIR_LIT_BY_HALF_A_SKY = 0.5;

public float dipOfTheHorizon(float share)
{
    return atan(sqrt(share * (2.0 + share)));
}

float turnsAround(float3 toward, float3 light)
{
    return frac((atan2(toward.z, toward.x) - atan2(light.z, light.x)) / (2.0 * PI));
}

public float2 skyAt(float3 toward, float3 light, float dip)
{
    float up = asin(clamp(toward.y, -1.0, 1.0)) + dip;
    float share = up / (0.5 * PI + signed(up) * dip);

    return float2(turnsAround(toward, light), 0.5 + 0.5 * signed(share) * sqrt(abs(share)));
}

public float3 skyFrom(float2 at, float3 light, float dip)
{
    float around = at.x * 2.0 * PI + atan2(light.z, light.x);
    float bent = at.y * 2.0 - 1.0;
    float up = signed(bent) * bent * bent * (0.5 * PI + signed(bent) * dip) - dip;

    return float3(cos(up) * cos(around), sin(up), cos(up) * sin(around));
}

public float besideTheHorizon(float down, float rows)
{
    float edge = 0.5 / rows;

    return down >= 0.5 ? clamp(down, 0.5 + edge, 1.0 - edge) : clamp(down, edge, 0.5 - edge);
}

public float kilometresOfALayer(float layer)
{
    float share = layer / float(LAYERS_OF_THE_SKIES - 1);

    return KILOMETRES_UP * share * share * share;
}

public float layerOf(float kilometres)
{
    return pow(saturate(kilometres / KILOMETRES_UP), 1.0 / 3.0) * float(LAYERS_OF_THE_SKIES - 1);
}

public float kilometresOfASlice(float slice)
{
    float share = slice / float(SLICES_OF_THE_HAZE - 1);

    return KILOMETRES_OF_HAZE * share * share;
}

public float sliceOf(float kilometres)
{
    return sqrt(saturate(kilometres / KILOMETRES_OF_HAZE)) * float(SLICES_OF_THE_HAZE - 1);
}

public float kilometresAloft(float share)
{
    return KILOMETRES_UP * share * share;
}

public float shareAloft(float kilometres)
{
    return sqrt(saturate(kilometres / KILOMETRES_UP));
}

public float3 countedOver(float3 lost, float far)
{
    static const float3 SMALL = 1e-3;

    float3 thick = lost * far;
    float3 thin = far * (1.0 - 0.5 * thick);

    return lerp((1.0 - exp(-thick)) / max(lost, 1e-12), thin, float3(thick < SMALL));
}

public float hazePhase(float forward, float cosine)
{
    float squared = forward * forward;
    float below = 1.0 + squared - 2.0 * forward * cosine;

    return 3.0 / (8.0 * PI) * ((1.0 - squared) * (1.0 + cosine * cosine))
        / ((2.0 + squared) * pow(max(below, 1e-4), 1.5));
}

public float airPhase(float cosine)
{
    return 3.0 / (16.0 * PI) * (1.0 + cosine * cosine);
}
