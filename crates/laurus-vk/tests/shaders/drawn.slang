import shared.geometry;

[[vk::binding(0, 0)]] StructuredBuffer<uint> heap;
[[vk::binding(1, 0)]] StructuredBuffer<Placing> placings;
[[vk::push_constant]] Looked looked;

struct Varying
{
    float4 position : SV_Position;
    nointerpolation uint number : NUMBER;
};

float snorm(uint packed, uint shift)
{
    int wide = int(packed << (16 - shift)) >> 16;

    return max(float(wide) / 32767.0, -1.0);
}

[shader("vertex")]
Varying vertexMain(uint corner : SV_VertexID, uint number : SV_StartInstanceLocation)
{
    uint at = looked.corners / 4 + corner * 2;
    uint first = heap[at];
    uint second = heap[at + 1];
    float3 position = float3(snorm(first, 0), snorm(first, 16), snorm(second, 0));
    Varying varying;

    varying.position = float4(mul(placings[number].clipFromObject, float4(position, 1.0)), 1.0);
    varying.number = number;

    return varying;
}

[shader("fragment")]
uint2 fragmentMain(Varying varying, uint triangle : SV_PrimitiveID) : SV_Target
{
    return uint2(varying.number + 1, triangle + 1);
}
