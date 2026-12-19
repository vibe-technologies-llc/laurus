import shared.chance;
import shared.drawn;
import shared.viewed;
import shared.world;

struct Varying
{
    float4 position : SV_Position;
    float2 at : TEXCOORD0;
    nointerpolation uint instance : INSTANCE;
};

[shader("vertex")]
Varying vertexMain(uint corner : SV_VertexID, uint number : SV_VulkanInstanceID)
{
    uint which = instanceDrawn(number);
    Instance instance = instances[which];
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));
    Varying varying;

    varying.position = mul(frame.clipFromWorld, float4(place, 1.0));
    varying.at = textureAt(instance.corners, corner);
    varying.instance = which;

    return varying;
}

[shader("fragment")]
uint2 fragmentMain(Varying varying, uint triangle : SV_PrimitiveID) : SV_Target
{
    Chance chance = Chance.of(uint2(varying.position.xy), frame.index, varying.instance);
    Reach reach;

    reach.over = ddx(varying.at);
    reach.under = ddy(varying.at);
    reach.level = -1.0;

    if (isCutAway(materials[instances[varying.instance].material], varying.at, reach, chance.one()))
    {
        discard;
    }

    return uint2(varying.instance + 1, triangle);
}
