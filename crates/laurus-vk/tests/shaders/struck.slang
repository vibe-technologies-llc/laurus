import shared.geometry;

[[vk::binding(0, 0)]] RaytracingAccelerationStructure traced;
[[vk::binding(1, 0)]] RWTexture2D<uint2> hit;
[[vk::push_constant]] Looked looked;

[shader("compute")]
[numthreads(8, 8, 1)]
void traceMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x >= looked.width || at.y >= looked.height)
    {
        return;
    }

    float2 clip = (float2(at.xy) + 0.5) / float2(looked.width, looked.height) * 2.0 - 1.0;
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;

    ray.Origin = float3(clip, 2.0);
    ray.Direction = float3(0.0, 0.0, -1.0);
    ray.TMin = 0.0;
    ray.TMax = 4.0;

    query.TraceRayInline(traced, RAY_FLAG_NONE, 0xff, ray);

    while (query.Proceed())
    {
        if (query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)
        {
            query.CommitNonOpaqueTriangleHit();
        }
    }

    hit[at.xy] = query.CommittedStatus() == COMMITTED_TRIANGLE_HIT
        ? uint2(query.CommittedInstanceID() + 1, query.CommittedPrimitiveIndex() + 1)
        : uint2(0);
}
