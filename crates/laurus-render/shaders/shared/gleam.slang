module gleam;

public static const uint NO_SIDES = 0;
public static const uint ONE_SIDE = 1;

public struct Gleam
{
    public float3 centre;
    public float radius;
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
