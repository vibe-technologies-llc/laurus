import shared.clusters;
import shared.drawn;
import shared.viewed;
import shared.world;

[shader("vertex")]
float4 vertexMain(
    uint index : SV_VertexID,
    int run : SV_StartVertexLocation,
    uint number : SV_VulkanInstanceID) : SV_Position
{
    Instance instance = instances[instanceDrawn(number)];
    uint corner = Vertex.of(heap, instance.clusters, uint(run), index).corner;
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));

    return isSeenThrough(instance) ? DRAWN_NOWHERE : mul(frame.clipFromWorld, float4(place, 1.0));
}

[shader("fragment")]
void fragmentMain()
{
}
