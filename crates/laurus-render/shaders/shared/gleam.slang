module gleam;

public static const uint NO_SIDES = 0;
public static const uint ONE_SIDE = 1;

public static const uint STAINS_ACROSS_A_CASCADE = 512;
public static const uint CASCADES_ACROSS_THE_STAINS = 2;
public static const float TEXELS_OF_A_STAIN = 2.0;
public static const float TEXELS_OF_A_CREST = 8.0;
public static const uint CRESTS_ACROSS_A_TILE = 8;
public static const float SHARE_OF_ITS_REACH_NEARBY = 0.25;

public uint2 cornerOfTheCascade(uint index)
{
    return uint2(index % CASCADES_ACROSS_THE_STAINS, index / CASCADES_ACROSS_THE_STAINS);
}

public struct Cascade
{
    public float4x4 clipFromWorld;
    public float texel;
    public float reach;
    public float fadesFrom;
    public float strays;

    public float metresDeep()
    {
        return 1.0 / length(clipFromWorld[2].xyz);
    }

    public float3 placeAt(float3 clip)
    {
        float3 found = 0.0;

        for (uint row = 0; row < 3; row++)
        {
            float3 axis = clipFromWorld[row].xyz;

            found += axis * ((clip[row] - clipFromWorld[row].w) / dot(axis, axis));
        }

        return found;
    }
};

public struct Gleam
{
    public float3 centre;
    public float radius;
    public float3 nearby;
    public float overItsReachSquared;
    public uint firstSide;
    public uint sides;
};

public struct Side
{
    public float3 seenFrom;
    public float nearest;
    public float3 right;
    public float spread;
    public float3 up;
    public float across;
    public float3 toward;
    public float2 corner;
    public float texelsAstray;
};

public struct Tile
{
    public uint side;
    public uint2 corner;
};

public static const uint NOTHING_KINDLED = 0xffffffff;

public struct Kindling
{
    public uint instance;
    public float reaches;
    public float3 along;
};
