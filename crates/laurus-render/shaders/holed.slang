import shared.clusters;
import shared.drawn;
import shared.holed;
import shared.viewed;
import shared.world;

struct Varying
{
    float4 position : SV_Position;
    float3 atAndAlpha : TEXCOORD0;
    nointerpolation uint instance : INSTANCE;
    ByCode byCode;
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
    uint corner = vertex.corner;
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));
    Varying varying;

    varying.position = isSeenThrough(instance)
        ? DRAWN_NOWHERE
        : mul(frame.clipFromWorld, float4(place, 1.0));
    varying.atAndAlpha = float3(textureAt(instance, corner), tintedAlphaOf(instance, corner));
    varying.instance = which;
    varying.byCode = ByCode.at(place, vertex.firstTriangle);

    return varying;
}

[shader("fragment")]
void fragmentMain(Varying varying, uint triangle : SV_PrimitiveID)
{
    if (isAHole(uint2(varying.position.xy), varying.instance, varying.atAndAlpha, varying.byCode, triangle))
    {
        discard;
    }
}
