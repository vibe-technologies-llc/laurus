import shared.holed;
import shared.thrown;
import shared.world;

struct Varying
{
    float4 position : SV_Position;
    float inside[SIDES_OF_A_LOOK] : SV_ClipDistance;
    float3 atAndAlpha : TEXCOORD0;
    nointerpolation uint instance : INSTANCE;
};

[shader("vertex")]
Varying vertexMain(uint corner : SV_VertexID, uint number : SV_VulkanInstanceID)
{
    Thrown thrown = thrownOnto(number, corner);
    Instance instance = instances[thrown.instance];
    Varying varying;

    varying.position = thrown.position;
    varying.inside = thrown.inside;
    varying.atAndAlpha = float3(textureAt(instance.corners, corner), tintedAlphaOf(instance, corner));
    varying.instance = thrown.instance;

    return varying;
}

[shader("fragment")]
void fragmentMain(Varying varying)
{
    if (isAHole(uint2(varying.position.xy), varying.instance, varying.atAndAlpha))
    {
        discard;
    }
}
