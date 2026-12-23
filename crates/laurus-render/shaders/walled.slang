import shared.echoes;
import shared.lighting;
import shared.probes;
import shared.slots;
import shared.world;

static const uint THREADS = 64;
static const uint TEXELS_A_THREAD = 4;

[[vk::binding(20, 0)]] StructuredBuffer<Lighting> lighting;
[[vk::binding(21, 0)]] RWStructuredBuffer<uint> walls;

uint nearestAlong(float3 from, float3 along, float spacing)
{
    RayQuery<RAY_FLAG_CULL_NON_OPAQUE> query;
    RayDesc ray;

    ray.Origin = from;
    ray.Direction = along;
    ray.TMin = 0.0;
    ray.TMax = CELLS_A_WALL_IS_KNOWN_WITHIN * spacing;

    query.TraceRayInline(traced, RAY_FLAG_NONE, NOT_CUT, ray);

    while (query.Proceed())
    {
    }

    if (query.CommittedStatus() != COMMITTED_TRIANGLE_HIT)
    {
        return NO_WALL;
    }

    Instance instance = instances[query.CommittedInstanceID()];
    Triangle triangle = triangleOf(instance, query.CommittedPrimitiveIndex());
    Reached reached = reachedIn(instance, triangle, query.CommittedTriangleBarycentrics());
    float3 facing = dot(reached.facing, along) > 0.0 ? -reached.facing : reached.facing;

    return packedWall(facing, along * (query.CommittedRayT() / spacing));
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(group);
    uint count;
    uint stride;

    lighting.GetDimensions(count, stride);

    if (number >= count * PROBES_OF_A_BLOCK)
    {
        return;
    }

    Lighting lit = lighting[number / PROBES_OF_A_BLOCK];
    uint probe = number % PROBES_OF_A_BLOCK;
    uint first = firstWallOf(lit.slot, probe);
    float3 from = placeOfTheProbe(lit, probe);
    bool knowsNone = lit.rounds == 0;

    for (uint one = 0; one < TEXELS_A_THREAD; one++)
    {
        if (!knowsNone && one != lit.rounds % TEXELS_A_THREAD)
        {
            continue;
        }

        uint along = thread * TEXELS_A_THREAD + one;
        uint2 texel = uint2(along % TEXELS_OF_DEPTH, along / TEXELS_OF_DEPTH);

        walls[first + along] = nearestAlong(from, alongTheTexel(texel, TEXELS_OF_DEPTH), lit.spacing);
    }
}
