import shared.holed;
import shared.thrown;
import shared.world;

struct Varying
{
    float4 position : SV_Position;
    float inside[SIDES_OF_A_LOOK] : SV_ClipDistance;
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
    Thrown thrown = thrownOnto(number, uint(run), index);
    Instance instance = instances[thrown.instance];
    Varying varying;

    varying.position = thrown.position;
    varying.inside = thrown.inside;
    varying.atAndAlpha = float3(textureAt(instance, thrown.corner), tintedAlphaOf(instance, thrown.corner));
    varying.instance = thrown.instance;
    varying.byCode = thrown.byCode;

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
