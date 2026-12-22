import shared.drawn;
import shared.viewed;
import shared.world;

[shader("vertex")]
float4 vertexMain(uint corner : SV_VertexID, uint number : SV_VulkanInstanceID) : SV_Position
{
    Instance instance = instances[instanceDrawn(number)];
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));

    return isSeenThrough(instance) ? DRAWN_NOWHERE : mul(frame.clipFromWorld, float4(place, 1.0));
}

[shader("fragment")]
void fragmentMain()
{
}
