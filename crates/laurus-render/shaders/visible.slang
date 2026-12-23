import shared.clusters;
import shared.drawn;
import shared.viewed;
import shared.world;

struct Varying
{
    float4 position : SV_Position;
    nointerpolation uint instance : INSTANCE;
    nointerpolation uint first : FIRST;
};

[shader("vertex")]
Varying vertexMain(
    uint index : SV_VertexID,
    int run : SV_StartVertexLocation,
    uint number : SV_VulkanInstanceID)
{
    uint which = instanceDrawn(number);
    Instance instance = instances[which];
    Vertex vertex = Vertex.of(heap, instance.clusters, uint(run), index);
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, vertex.corner));
    Varying varying;

    varying.position = mul(frame.clipFromWorld, float4(place, 1.0));
    varying.instance = which;
    varying.first = vertex.firstTriangle;

    return varying;
}

[shader("fragment")]
uint2 fragmentMain(Varying varying, uint triangle : SV_PrimitiveID) : SV_Target
{
    return uint2(varying.instance + 1, varying.first + triangle);
}
