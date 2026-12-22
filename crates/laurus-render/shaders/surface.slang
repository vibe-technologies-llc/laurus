import shared.cloud;
import shared.fog;
import shared.viewed;
import shared.shape;
import shared.wanting;
import shared.wearing;
import shared.world;

[[vk::binding(5, 0)]] Texture2D<uint2> seen;
[[vk::binding(6, 0)]] RWTexture2D<float4> diffuse;
[[vk::binding(7, 0)]] RWTexture2D<float4> specular;
[[vk::binding(8, 0)]] RWTexture2D<float4> glow;
[[vk::binding(9, 0)]] RWTexture2D<float4> facing;
[[vk::binding(10, 0)]] RWTexture2D<float> away;
[[vk::binding(11, 0)]] RWTexture2D<float4> motion;

static const float MOST_IN_A_HALF = 60000.0;
static const float DEEP_IN_THE_CLOUDS = 0.3;
static const float EDGE_ON = 1e-24;

float2 betweenCorners(float3 a, float3 b, float3 c, float3 along)
{
    float3 first = b - a;
    float3 second = c - a;
    float3 crossed = cross(along, second);
    float whole = dot(first, crossed);

    if (abs(whole) < EDGE_ON)
    {
        return 1.0 / 3.0;
    }

    float inverse = 1.0 / whole;
    float over = -dot(a, crossed) * inverse;
    float under = dot(along, cross(-a, first)) * inverse;

    return float2(over, under);
}

float2 onScreen(float4x4 clipFromWorld, float3 place)
{
    float4 clip = mul(clipFromWorld, float4(place, 1.0));

    return (clip.xy / clip.w * 0.5 + 0.5) * float2(frame.size);
}

float3 gridPlaceBefore(Instance instance, uint triangle, Triangle now, float2 between)
{
    float3 places[3] = {
        now.corners[0].position,
        now.corners[1].position,
        now.corners[2].position };

    if (instance.cornersBefore != instance.corners)
    {
        uint3 corners = cornersOf(instance, triangle);

        places[0] = gridPlace(instance.cornersBefore, corners.x);
        places[1] = gridPlace(instance.cornersBefore, corners.y);
        places[2] = gridPlace(instance.cornersBefore, corners.z);
    }

    return places[0] * (1.0 - between.x - between.y)
        + places[1] * between.x
        + places[2] * between.y;
}

float4 whereTheSkyWas(float3 along)
{
    Crossing crossing = crossingTheClouds(0.0, normalize(along), WITHOUT_END);

    if (frame.clouds.there == 0 || !crossing.isAny())
    {
        return float4(along, 0.0);
    }

    float far = lerp(crossing.near, crossing.far, DEEP_IN_THE_CLOUDS);
    float3 drifted = float3(frame.clouds.drifted.x, 0.0, frame.clouds.drifted.y);

    return float4(normalize(along) * max(far, 1.0) - drifted, 1.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    resolves<false>(thread.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void decalledMain(uint3 thread : SV_DispatchThreadID)
{
    resolves<true>(thread.xy);
}

void resolves<let SHOWS_DECALS : bool>(uint2 pixel)
{
    if (any(pixel >= frame.size))
    {
        return;
    }

    uint2 found = seen[pixel];
    float2 at = float2(pixel) + 0.5 - frame.jitter;
    float3 along = throughPixel(at);

    if (found.x == 0)
    {
        float4 before = mul(frame.clipFromWorldBefore, whereTheSkyWas(along));

        diffuse[pixel] = 0.0;
        specular[pixel] = 0.0;
        glow[pixel] = 0.0;
        facing[pixel] = 0.0;
        away[pixel] = 0.0;
        motion[pixel] = before.w > 0.0
            ? float4((before.xy / before.w * 0.5 + 0.5) * float2(frame.size) - at, 0.0, 0.0)
            : float4(0.0);

        return;
    }

    Instance instance = instances[found.x - 1];
    Triangle triangle = triangleOf(instance, found.y);
    float3 a = placed(instance.worldFromGrid, triangle.corners[0].position);
    float3 b = placed(instance.worldFromGrid, triangle.corners[1].position);
    float3 c = placed(instance.worldFromGrid, triangle.corners[2].position);
    float2 between = betweenCorners(a, b, c, along);
    float2 nextOver = betweenCorners(a, b, c, throughPixel(at + float2(1.0, 0.0)));
    float2 nextUnder = betweenCorners(a, b, c, throughPixel(at + float2(0.0, 1.0)));
    float2 first = triangle.corners[1].at - triangle.corners[0].at;
    float2 second = triangle.corners[2].at - triangle.corners[0].at;

    between = saturate(between);
    between /= max(between.x + between.y, 1.0);

    Reach reach;

    reach.over = heldToATexture(
        first * (nextOver.x - between.x) + second * (nextOver.y - between.y));
    reach.under = heldToATexture(
        first * (nextUnder.x - between.x) + second * (nextUnder.y - between.y));
    reach.level = -1.0;

    Reached reached = reachedIn(instance, triangle, between);
    Laying laying = Laying.onATriangle(instance, found.y, between, reached.at, reach);

    laying.over = nextOver - between;
    laying.under = nextUnder - between;

    Material material = tinted(materials[instance.material], instance, found.y, between);
    float3 toward = -normalize(along);
    Bared bared;
    Surface surface = surfaceOf(instance, reached, material, laying, toward, bared);

    if (SHOWS_DECALS)
    {
        wearsItsDecals(
            surface,
            bared,
            found.x - 1,
            Footprint.ofAPixel(
                (b - a) * laying.over.x + (c - a) * laying.over.y,
                (b - a) * laying.under.x + (c - a) * laying.under.y),
            toward);
    }

    takesItsTurnToTell(pixel);
    tellsWhatAPixelWants(material, laying);

    float3 before = placed(
        instance.worldFromGridBefore,
        gridPlaceBefore(instance, found.y, triangle, between));

    diffuse[pixel] = float4(surface.diffuse, transmissionOf(surface));
    specular[pixel] = float4(surface.specular, surface.roughness);
    glow[pixel] = float4(
        min(surface.glow, MOST_IN_A_HALF),
        found.y < instance.coarseFrom
            ? surface.bulge
            : -(surface.bulge + metresOfAShownPixel(length(surface.place))));
    facing[pixel] = float4(folded(surface.normal), folded(surface.facing));
    away[pixel] = dot(surface.place, frame.forward);
    motion[pixel] = float4(
        onScreen(frame.clipFromWorldBefore, before) - at,
        mul(frame.clipFromWorldBefore, float4(before, 1.0)).w,
        0.0);
}
