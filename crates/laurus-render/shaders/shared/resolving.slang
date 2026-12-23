module resolving;

import shared.shape;
import shared.viewed;
import shared.wearing;
import shared.weathering;
import shared.world;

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

public float2 onScreen(float4x4 clipFromWorld, float3 place)
{
    float4 clip = mul(clipFromWorld, float4(place, 1.0));

    return (clip.xy / clip.w * 0.5 + 0.5) * float2(frame.size);
}

float3 gridPlaceBefore(Instance instance, uint3 corners, Triangle now, float2 between)
{
    float3 places[3] = {
        now.corners[0].position,
        now.corners[1].position,
        now.corners[2].position };

    if (instance.cornersBefore != instance.corners)
    {
        places[0] = gridPlace(instance.cornersBefore, corners.x);
        places[1] = gridPlace(instance.cornersBefore, corners.y);
        places[2] = gridPlace(instance.cornersBefore, corners.z);
    }

    return places[0] * (1.0 - between.x - between.y)
        + places[1] * between.x
        + places[2] * between.y;
}

public struct Covered
{
    public Instance instance;
    public Material material;
    public uint3 corners;
    public Triangle triangle;
    public Laying laying;
    public float2 between;
    public Surface surface;

    public float3 moved(float2 at)
    {
        float3 before = placed(
            instance.worldFromGridBefore,
            gridPlaceBefore(instance, corners, triangle, between));

        return float3(
            onScreen(frame.clipFromWorldBefore, before) - at,
            mul(frame.clipFromWorldBefore, float4(before, 1.0)).w);
    }
};

public Covered coveredBy<let SHOWS_DECALS : bool, let SHOWS_WEATHER : bool>(uint2 found, float2 at, float3 along)
{
    Instance instance = instances[found.x - 1];
    uint3 corners = cornersSeen(instance, found.y);
    Triangle triangle = triangleAmong(instance, corners);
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
    Laying laying = Laying.among(instance, corners, between, reached.at, reach);

    laying.over = nextOver - between;
    laying.under = nextUnder - between;

    Material material = tintedAmong(materials[instance.material], instance, corners, between);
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

    if (SHOWS_WEATHER)
    {
        wearsTheWeather(
            surface,
            bared,
            found.x - 1,
            metresOfAShownPixel(length(surface.place)) / max(abs(dot(surface.facing, toward)), 0.1),
            toward);
    }

    Covered covered;

    covered.instance = instance;
    covered.material = material;
    covered.corners = corners;
    covered.triangle = triangle;
    covered.laying = laying;
    covered.between = between;
    covered.surface = surface;

    return covered;
}

public float farAlong(uint2 found, float3 along)
{
    Instance instance = instances[found.x - 1];
    uint3 corners = cornersSeen(instance, found.y);
    Triangle triangle = triangleAmong(instance, corners);
    float3 a = placed(instance.worldFromGrid, triangle.corners[0].position);
    float3 b = placed(instance.worldFromGrid, triangle.corners[1].position);
    float3 c = placed(instance.worldFromGrid, triangle.corners[2].position);
    float3 crossed = cross(b - a, c - a);
    float facing = dot(crossed, along);
    float far = dot(crossed, a) / facing;

    return abs(facing) > EDGE_ON && isfinite(far) ? max(far, 0.0) : 0.0;
}
