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
    uint corner : SV_VertexID,
    int first : SV_StartVertexLocation,
    uint number : SV_VulkanInstanceID)
{
    uint which = instanceDrawn(number);
    Instance instance = instances[which];
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));
    Varying varying;

    varying.position = mul(frame.clipFromWorld, float4(place, 1.0));
    varying.instance = which;
    varying.first = uint(first);

    return varying;
}

[shader("fragment")]
uint2 fragmentMain(Varying varying, uint triangle : SV_PrimitiveID) : SV_Target
{
    return uint2(varying.instance + 1, varying.first + triangle);
}
