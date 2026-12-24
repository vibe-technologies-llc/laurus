import laurus;

#include TEXT_OF_THE_MATERIAL

static const float METRES_A_MILLIMETRE = 1e-3;

[noinline]
void laurusWorks(
    uint4 rows,
    uint beside,
    uint cornersAt,
    uint3 corners,
    float2 between,
    float4 spans,
    float metres,
    float2 at,
    float4 reached,
    float level,
    float4 alongX,
    float4 alongY,
    float4 alongZ,
    float3 fromTheEye,
    float3 place,
    float3 normal,
    float4 tangent,
    float seconds,
    uint thing,
    inout float3 colour,
    inout float3 finish,
    inout float3 leaned,
    inout float4 glow)
{
    Surface found = surfaceAt(
        placeOf(
            beside, cornersAt, corners, between, spans, metres, at, reached, level,
            alongX, alongY, alongZ, fromTheEye, place, normal, tangent, seconds, thing),
        propertiesOf<Properties>(rows));

    float metal = found.metal;

#if defined(CUTS_AS_TIME_GOES)
    metal = laurusCutInTime(found.alpha, metal);
#elif defined(CUTS_BY_ITS_ALPHA)
    metal = laurusCut(found.alpha, metal);
#endif

#ifdef LETS_LIGHT_THROUGH
    metal = laurusLets(found.letsThrough, metal);
#endif

#ifdef GIVES_A_SHEEN
    metal = laurusSheens(found.sheen, found.sheenRoughness, metal);
#endif

#ifdef LETS_LIGHT_SEEP
    metal = laurusSeeps(found.seepsMillimetres * METRES_A_MILLIMETRE, found.seeps, found.seepsForward, metal);
#endif

#ifdef GIVES_A_COAT
    metal = laurusCoats(found.coat, found.coatRoughness, found.coatNormal, metal);
#endif

#ifdef GIVES_A_GRAIN
    metal = laurusGrains(found.grain, found.grainAlong, metal);
#endif

    colour = found.colour;
    finish = float3(metal, found.roughness, found.occlusion);
    leaned = found.normal;
    glow = float4(found.glow, found.reflectance);
}

struct Given
{
    uint4 rows;
    uint beside;
    uint cornersAt;
    uint3 corners;
    float2 between;
    float4 spans;
    float metres;
    float2 at;
    float4 reached;
    float level;
    float4 alongX;
    float4 alongY;
    float4 alongZ;
    float3 fromTheEye;
    float3 place;
    float3 normal;
    float4 tangent;
    float seconds;
    uint thing;
};

struct Found
{
    float3 colour;
    float3 finish;
    float3 leaned;
    float4 glow;
};

[[vk::binding(0, 0)]] StructuredBuffer<Given> laurusGiven;
[[vk::binding(1, 0)]] RWStructuredBuffer<Found> laurusFound;

[shader("compute")]
[numthreads(1, 1, 1)]
void laurusMain(uniform Properties laurusProperties)
{
    Given given = laurusGiven[0];
    float3 colour = 0.0;
    float3 finish = 0.0;
    float3 leaned = 0.0;
    float4 glow = 0.0;

    laurusWorks(
        given.rows,
        given.beside,
        given.cornersAt,
        given.corners,
        given.between,
        given.spans,
        given.metres,
        given.at,
        given.reached,
        given.level,
        given.alongX,
        given.alongY,
        given.alongZ,
        given.fromTheEye,
        given.place,
        given.normal,
        given.tangent,
        given.seconds,
        given.thing,
        colour,
        finish,
        leaned,
        glow);

    laurusFound[0].colour = colour;
    laurusFound[0].finish = finish;
    laurusFound[0].leaned = leaned;
    laurusFound[0].glow = glow;
}
