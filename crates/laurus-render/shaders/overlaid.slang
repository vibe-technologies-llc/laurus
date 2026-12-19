import shared.hiding;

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
    public float ahead;
    public float leftBehind;
};

public struct Overlaid
{
    public float2 size;
    public float2 worldAt;
    public float2 worldSize;
    public uint hides;
};

[[vk::binding(0, 0)]] StructuredBuffer<OverlaidCorner> corners;
[[vk::binding(1, 0)]] StructuredBuffer<uint> indices;
[[vk::binding(2, 0)]] StructuredBuffer<OverlaidPiece> pieces;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] Texture2D<float> away;
[[vk::binding(0, 1)]] Texture2D<float4> textures[];
[[vk::push_constant]] Overlaid overlaid;

struct Varying
{
    float4 position : SV_Position;
    float4 colour : COLOR0;
    float2 within : TEXCOORD0;
    nointerpolation uint sheet : SHEET;
    nointerpolation float ahead : AHEAD;
    nointerpolation float leftBehind : LEFT_BEHIND;
};

float shareBeforeTheWorld(float2 place, float ahead)
{
    if (overlaid.hides == 0 || ahead <= 0.0)
    {
        return 1.0;
    }

    uint2 size;

    away.GetDimensions(size.x, size.y);

    float2 at = (place - overlaid.worldAt) / overlaid.worldSize * float2(size) - 0.5;
    int2 first = int2(floor(at));
    float2 between = at - float2(first);
    float nearest = leastThatHidesNothing(ahead);
    float share = 0.0;

    for (int corner = 0; corner < 4; corner++)
    {
        int2 aside = int2(corner & 1, corner >> 1);
        float there = away[uint2(clamp(first + aside, int2(0), int2(size) - 1))];
        float2 weights = lerp(1.0 - between, between, float2(aside));

        share += there <= 0.0 || there >= nearest ? weights.x * weights.y : 0.0;
    }

    return share;
}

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
    varying.ahead = piece.ahead;
    varying.leftBehind = piece.leftBehind;

    return varying;
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    return varying.colour * textures[varying.sheet].Sample(smooth, varying.within)
        * lerp(varying.leftBehind, 1.0, shareBeforeTheWorld(varying.position.xy, varying.ahead));
}
