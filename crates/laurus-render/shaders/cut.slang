import shared.chance;
import shared.clusters;
import shared.drawn;
import shared.viewed;
import shared.world;

struct Varying
{
    float4 position : SV_Position;
    float3 atAndAlpha : TEXCOORD0;
    nointerpolation uint instance : INSTANCE;
    nointerpolation uint first : FIRST;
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
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, vertex.corner));
    Varying varying;

    varying.position = mul(frame.clipFromWorld, float4(place, 1.0));
    varying.atAndAlpha = float3(textureAt(instance, vertex.corner), tintedAlphaOf(instance, vertex.corner));
    varying.instance = which;
    varying.first = vertex.firstTriangle;
    varying.byCode = ByCode.at(place, vertex.firstTriangle);

    return varying;
}

[shader("fragment")]
uint2 fragmentMain(Varying varying, uint triangle : SV_PrimitiveID) : SV_Target
{
    Chance chance = Chance.of(uint2(varying.position.xy), frame.index, varying.instance);
    float2 at = varying.atAndAlpha.xy;
    Reach reach;

    reach.over = ddx(at);
    reach.under = ddy(at);
    reach.level = -1.0;

    Material material = materials[instances[varying.instance].material];

    material.colour.a *= varying.atAndAlpha.z;

    bool isAHole = CODES_CUT && isCutByCode(material)
        ? alphaSeenByCode(varying.instance, varying.byCode, triangle) <= chance.one()
        : isCutAway(material, at, reach, chance.one());

    if (isAHole)
    {
        discard;
    }

    return uint2(varying.instance + 1, varying.first + triangle);
}
