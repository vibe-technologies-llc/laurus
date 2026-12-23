module looking;

public static const uint BITS_OF_WHAT_IS_DRAWN = 26;

static const uint WHAT_IS_DRAWN = (1u << BITS_OF_WHAT_IS_DRAWN) - 1;

public struct Looking
{
    public float4x4 clipFromWorld;
    public float2 scaled;
    public float2 shifted;
    public uint2 across;
    public float depthAtItsEnd;
    public float3 from;
    public float aMetreAway;
    public uint leavesOut;
};

public uint numberSeenBy(uint look, uint number)
{
    return look << BITS_OF_WHAT_IS_DRAWN | number;
}

public uint lookOf(uint number)
{
    return number >> BITS_OF_WHAT_IS_DRAWN;
}

public uint whatIsDrawnBy(uint number)
{
    return number & WHAT_IS_DRAWN;
}
