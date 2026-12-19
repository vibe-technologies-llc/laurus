module boxed;

public static const uint IS_CUT = 0x80000000;
public static const uint IS_A_SPRIG = 0x40000000;
public static const uint DETAIL_OF_A_SPRIG = 0x3fffffff;
public static const uint STOOD_NOWHERE = 0xffffffff;

public struct Boxed
{
    public float3x4 worldFromBox;
    public uint firstIndex;
    public uint indices;
    public uint kind;
    public uint slotBefore;

    public static Boxed nothing()
    {
        Boxed boxed;

        boxed.worldFromBox = float3x4(0.0);
        boxed.firstIndex = 0;
        boxed.indices = 0;
        boxed.kind = 0;
        boxed.slotBefore = STOOD_NOWHERE;

        return boxed;
    }

    public bool isThere()
    {
        return indices != 0;
    }
};

public struct Standing
{
    public float4 rows[3];
    public uint number;
    public uint flags;
    public uint2 bottom;

    public static Standing nothing()
    {
        Standing standing;

        standing.rows[0] = 0.0;
        standing.rows[1] = 0.0;
        standing.rows[2] = 0.0;
        standing.number = 0;
        standing.flags = 0;
        standing.bottom = 0;

        return standing;
    }
};

public float3x4 boxedIn(float3x4 worldFromGrid, float3 centre, float3 halves)
{
    float3x4 boxed;

    for (uint row = 0; row < 3; row++)
    {
        boxed[row] = float4(
            worldFromGrid[row].xyz * halves,
            dot(worldFromGrid[row].xyz, centre) + worldFromGrid[row].w);
    }

    return boxed;
}
