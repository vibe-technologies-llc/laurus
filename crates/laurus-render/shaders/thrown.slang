import shared.thrown;

struct Varying
{
    float4 position : SV_Position;
    float inside[SIDES_OF_A_LOOK] : SV_ClipDistance;
};

[shader("vertex")]
Varying vertexMain(
    uint index : SV_VertexID,
    int run : SV_StartVertexLocation,
    uint number : SV_VulkanInstanceID)
{
    Thrown thrown = thrownOnto(number, uint(run), index);
    Varying varying;

    varying.position = thrown.position;
    varying.inside = thrown.inside;

    return varying;
}

[shader("fragment")]
void fragmentMain()
{
}
