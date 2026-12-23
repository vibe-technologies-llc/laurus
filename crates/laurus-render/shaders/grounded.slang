import shared.fog;
import shared.shape;
import shared.viewed;
import shared.world;

static const uint EVERY_KIND = 0xff;

[[vk::binding(5, 0)]] RaytracingAccelerationStructure traced;
[[vk::binding(6, 0)]] Texture2D<uint2> seen;
[[vk::binding(7, 0)]] Texture2D<float4> diffuse;
[[vk::binding(8, 0)]] Texture2D<float4> facing;
[[vk::binding(9, 0)]] Texture2D<float> away;
[[vk::binding(10, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> glow;

float3 windingOf(Instance instance, uint3 corners)
{
    float3 a = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.x));
    float3 b = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.y));
    float3 c = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.z));

    return cross(b - a, c - a);
}

struct Finest
{
    uint slot;
    uint triangle;
    float2 between;
    float lifted;

    float bulgeToward(float3 outward)
    {
        Instance instance = instances[slot];
        Reached reached = reachedIn(instance, triangleOf(instance, triangle), between);
        float3 bulge = dot(reached.normal, outward) < 0.0 ? reached.bulgeUnder : reached.bulgeOver;

        return max(dot(bulge, outward), 0.0);
    }
};

Finest finestBeside(uint2 found, float3 place, float3 outward, float reach)
{
    Instance instance = instances[found.x - 1];
    float3 winding = windingOf(instance, cornersSeen(instance, found.y));
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Finest finest;

    finest.lifted = WITHOUT_END;

    ray.Origin = place + outward * reach;
    ray.Direction = -outward;
    ray.TMin = 0.0;
    ray.TMax = 2.0 * reach;

    query.TraceRayInline(traced, RAY_FLAG_FORCE_NON_OPAQUE, EVERY_KIND, ray);

    while (query.Proceed())
    {
        uint slot = query.CandidateInstanceID();
        uint triangle = query.CandidatePrimitiveIndex();
        float lifted = reach - query.CandidateTriangleRayT();

        if (instances[slot].corners == instance.corners
            && abs(lifted) < abs(finest.lifted)
            && dot(windingOf(instances[slot], cornersOf(instances[slot], triangle)), winding) > 0.0)
        {
            finest.slot = slot;
            finest.triangle = triangle;
            finest.between = query.CandidateTriangleBarycentrics();
            finest.lifted = lifted;
        }
    }

    return finest;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float4 shining = glow[pixel];

    if (shining.a >= 0.0)
    {
        return;
    }

    float3 place = throughPixel(float2(pixel) + 0.5 - frame.jitter) * away[pixel];
    float3 outward = unfolded(facing[pixel].zw);
    Finest finest = finestBeside(
        seen[pixel],
        place,
        outward,
        metresOfAShownPixel(length(place)));

    if (finest.lifted == WITHOUT_END)
    {
        return;
    }

    Surface surface;

    surface.transmitsAs(diffuse[pixel].a);

    float strays = surface.letsThrough > 0.0 ? abs(finest.lifted) : max(finest.lifted, 0.0);

    glow[pixel] = float4(shining.rgb, -(strays + finest.bulgeToward(outward)));
}
