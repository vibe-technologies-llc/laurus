import shared.thrown;

struct Varying
{
    float4 position : SV_Position;
    float inside[SIDES_OF_A_LOOK] : SV_ClipDistance;
};

[shader("vertex")]
Varying vertexMain(uint corner : SV_VertexID, uint number : SV_VulkanInstanceID)
{
    Thrown thrown = thrownOnto(number, corner);
    Varying varying;

    varying.position = thrown.position;
    varying.inside = thrown.inside;

    return varying;
}

[shader("fragment")]
void fragmentMain()
{
}
