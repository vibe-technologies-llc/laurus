import shared.air;
import shared.viewed;

static const uint STEPS = 40;

[[vk::binding(1, 0)]] RWTexture2D<float4> passed;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint height;

    passed.GetDimensions(width, height);

    if (thread.x >= width || thread.y >= height)
    {
        return;
    }

    float up;
    float cosine;

    passedFrom(float2(thread.xy) / float2(width - 1, height - 1), up, cosine);

    float3 from = float3(0.0, up, 0.0);
    float3 along = float3(sqrt(max(1.0 - cosine * cosine, 0.0)), cosine, 0.0);
    float step = toSphere(from, along, TOP) / float(STEPS);
    float3 depth = 0.0;

    for (uint index = 0; index < STEPS; index++)
    {
        depth += airAt(length(from + along * (step * (float(index) + 0.5))), frame.haze).taken * step;
    }

    passed[thread.xy] = float4(exp(-depth), 1.0);
}
