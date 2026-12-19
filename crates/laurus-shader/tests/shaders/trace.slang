import shared.lighting;

struct Carried
{
    float3 radiance;
    uint depth;
};

[[vk::binding(0, 0)]] RaytracingAccelerationStructure scene;
[[vk::binding(1, 0)]] RWTexture2D<float4> target;
[[vk::binding(2, 0)]] Sampler2D sky;
[[vk::binding(3, 0)]] RWStructuredBuffer<Light> chosen;
[[vk::binding(4, 0)]] Texture2D<float4> four[4];

[shader("raygeneration")]
void rayGen()
{
    RayDesc ray;
    Carried carried;

    ray.Origin = float3(0.0);
    ray.Direction = float3(0.0, 0.0, 1.0);
    ray.TMin = 0.0;
    ray.TMax = 1.0e9;
    carried.radiance = float3(0.0);
    carried.depth = 0;

    TraceRay(scene, 0, 0xff, 0, 1, 0, ray, carried);

    target[DispatchRaysIndex().xy] = float4(carried.radiance, 1.0) + four[1].Load(int3(0));
    chosen[0].flags = carried.depth;
}

[shader("miss")]
void missed(inout Carried carried)
{
    carried.radiance = sky.SampleLevel(float2(0.5), 0.0).rgb;
}

[shader("closesthit")]
void struck(inout Carried carried, in BuiltInTriangleIntersectionAttributes at)
{
    carried.radiance = float3(at.barycentrics, 0.0);
    carried.depth = 1;
}
