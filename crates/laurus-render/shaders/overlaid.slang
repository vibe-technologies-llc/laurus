public struct OverlaidCorner
{
    public float2 at;
    public float2 within;
    public uint colour;
};

public struct OverlaidPiece
{
    public uint firstIndex;
    public uint sheet;
};

public struct Overlaid
{
    public float2 size;
};

[[vk::binding(0, 0)]] StructuredBuffer<OverlaidCorner> corners;
[[vk::binding(1, 0)]] StructuredBuffer<uint> indices;
[[vk::binding(2, 0)]] StructuredBuffer<OverlaidPiece> pieces;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(0, 1)]] Texture2D<float4> textures[];
[[vk::push_constant]] Overlaid overlaid;

struct Varying
{
    float4 position : SV_Position;
    float4 colour : COLOR0;
    float2 within : TEXCOORD0;
    nointerpolation uint sheet : SHEET;
};

[shader("vertex")]
Varying vertexMain(uint corner : SV_VertexID, uint number : SV_StartInstanceLocation)
{
    OverlaidPiece piece = pieces[number];
    OverlaidCorner held = corners[indices[piece.firstIndex + corner]];
    uint4 parts = (held.colour >> uint4(0, 8, 16, 24)) & 0xff;
    Varying varying;

    varying.position = float4(held.at / overlaid.size * 2.0 - 1.0, 0.0, 1.0);
    varying.colour = float4(parts) / 255.0;
    varying.within = held.within;
    varying.sheet = piece.sheet;

    return varying;
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    return varying.colour * textures[varying.sheet].SampleLevel(smooth, varying.within, 0.0);
}
