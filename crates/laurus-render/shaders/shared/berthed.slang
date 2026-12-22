module berthed;

public struct Stand
{
    public int3 cell;
    public float3 within;
    public float3x3 turned;
    public uint corners;

    public float3x4 seenFrom(int3 cellOfTheEye, float3 withinOfTheEye)
    {
        float3 at = float3(cell - cellOfTheEye) + (within - withinOfTheEye);

        return float3x4(
            float4(turned[0], at.x),
            float4(turned[1], at.y),
            float4(turned[2], at.z));
    }
};

public struct Berth
{
    public Stand stands;
    public uint firstIndex;
    public uint indices;
    public uint material;
    public uint firstLight;
    public uint boughs;
    public uint slotAmongTheBoughs;
    public uint beside;
    public uint stillness;
    public uint thing;
    public uint2 bottom;
    public float3 boxCentre;
    public float3 boxHalves;
    public uint changedAt;
    public uint change;
    public uint clusters;
};
