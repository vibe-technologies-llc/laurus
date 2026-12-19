struct Flat
{
    float4 colour;
};

[[vk::push_constant]] Flat flat;

[shader("vertex")]
float4 vertexMain(uint index : SV_VertexID) : SV_Position
{
    return float4(float2((index << 1) & 2, index & 2) * 2.0 - 1.0, 0.0, 1.0);
}

[shader("fragment")]
float4 fragmentMain() : SV_Target
{
    return flat.colour;
}
