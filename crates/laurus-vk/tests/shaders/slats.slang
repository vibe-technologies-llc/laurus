struct Slats
{
    float2 moved;
    float2 jitter;
    float2 motion;
    float away;
};

[[vk::binding(0, 0)]] RWTexture2D<float4> light;
[[vk::binding(1, 0)]] RWTexture2D<float> depth;
[[vk::binding(2, 0)]] RWTexture2D<float2> motion;
[[vk::push_constant]] Slats slats;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    uint2 size;

    light.GetDimensions(size.x, size.y);

    float2 seen = (float2(at.xy) + 0.5 - slats.jitter) / float2(size) - slats.moved;
    bool isLit = frac(dot(seen, float2(150.0, 40.0))) < 0.5;

    light[at.xy] = float4(isLit ? float3(1.0, 0.8, 0.6) : float3(0.1, 0.1, 0.2), 1.0);
    depth[at.xy] = slats.away;
    motion[at.xy] = slats.motion;
}
