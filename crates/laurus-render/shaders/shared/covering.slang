module covering;

public struct Varying
{
    public float4 position : SV_Position;
    public float2 at : TEXCOORD0;
};

public Varying covering(uint index)
{
    Varying varying;
    float2 at = float2((index << 1) & 2, index & 2);

    varying.at = at;
    varying.position = float4(at * 2.0 - 1.0, 0.0, 1.0);

    return varying;
}
