import shared.viewed;
import shared.world;

public struct Cast
{
    public uint instance;
    public uint outline;
};

public struct Casting
{
    public float4x4 clipFromWorld;
};

[[vk::binding(5, 0)]] StructuredBuffer<Cast> casts;
[[vk::push_constant]] Casting casting;

static const float HALF_A_CHANCE = 0.5;

struct Varying
{
    float4 position : SV_Position;
    float2 at : TEXCOORD0;
    float ahead : AHEAD;
    nointerpolation uint number : NUMBER;
};

[shader("vertex")]
Varying vertexMain(uint corner : SV_VertexID, uint number : SV_StartInstanceLocation)
{
    Instance instance = instances[casts[number].instance];
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));
    Varying varying;

    varying.position = mul(casting.clipFromWorld, float4(place, 1.0));
    varying.at = textureAt(instance.corners, corner);
    varying.ahead = varying.position.w;
    varying.number = number;

    return varying;
}

[shader("fragment")]
uint2 fragmentMain(Varying varying) : SV_Target
{
    Cast cast = casts[varying.number];
    Reach reach;

    reach.over = ddx(varying.at);
    reach.under = ddy(varying.at);
    reach.level = -1.0;

    if (isCutAway(materials[instances[cast.instance].material], varying.at, reach, HALF_A_CHANCE))
    {
        discard;
    }

    return uint2(cast.outline + 1, asuint(varying.ahead));
}
