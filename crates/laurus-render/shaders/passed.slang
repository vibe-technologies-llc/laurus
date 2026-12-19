import shared.air;

static const uint STEPS = 40;

[[vk::binding(1, 0)]] RWTexture2D<float4> passedLow;
[[vk::binding(2, 0)]] RWTexture2D<float4> passedHigh;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint height;

    passedLow.GetDimensions(width, height);

    if (thread.x >= width || thread.y >= height)
    {
        return;
    }

    float up;
    float cosine;

    passedFrom(float2(thread.xy) / float2(width - 1, height - 1), up, cosine);

    float3 from = float3(0.0, up, 0.0);
    float3 along = float3(sqrt(max(1.0 - cosine * cosine, 0.0)), cosine, 0.0);
    float step = toSphere(from, along, dome.top) / float(STEPS);
    Bands depth = 0.0;

    for (uint index = 0; index < STEPS; index++)
    {
        depth += airAt(length(from + along * (step * (float(index) + 0.5)))).taken * step;
    }

    Bands left = passingThrough(depth, 1.0);

    passedLow[thread.xy] = left[0];
    passedHigh[thread.xy] = left[1];
}
