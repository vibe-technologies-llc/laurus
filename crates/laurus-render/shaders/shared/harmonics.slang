module harmonics;

import shared.shape;

public static const uint TERMS = 9;
public static const uint TERM_FROM_ABOVE = TERMS;
public static const uint TERM_FROM_BELOW = TERMS + 1;
public static const uint TERMS_OF_THE_SKY = TERMS + 2;

static const float OF_THE_MEAN = 0.282095;
static const float OF_A_SLOPE = 0.488603;
static const float OF_A_SADDLE = 1.092548;
static const float OF_THE_BULGE = 0.315392;
static const float OF_THE_STRETCH = 0.546274;
static const float3 COSINE_OF_EACH_BAND = float3(PI, 2.0 * PI / 3.0, PI / 4.0);

public struct Terms
{
    public float of[TERMS];

    public static Terms toward(float3 along)
    {
        Terms terms;

        terms.of[0] = OF_THE_MEAN;
        terms.of[1] = OF_A_SLOPE * along.y;
        terms.of[2] = OF_A_SLOPE * along.z;
        terms.of[3] = OF_A_SLOPE * along.x;
        terms.of[4] = OF_A_SADDLE * along.x * along.y;
        terms.of[5] = OF_A_SADDLE * along.y * along.z;
        terms.of[6] = OF_THE_BULGE * (3.0 * along.z * along.z - 1.0);
        terms.of[7] = OF_A_SADDLE * along.x * along.z;
        terms.of[8] = OF_THE_STRETCH * (along.x * along.x - along.y * along.y);

        return terms;
    }
};

public uint bandOf(uint term)
{
    return term == 0 ? 0 : term < 4 ? 1 : 2;
}

public float cosineOfTheBand(uint band)
{
    return COSINE_OF_EACH_BAND[band];
}

public float3 meanGivenTheFirst(float3 first)
{
    return first * OF_THE_MEAN;
}
