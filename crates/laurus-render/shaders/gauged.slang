static const uint A_SIDE = 64;
static const float PAST_ANY = 3.4e38;

struct Gauging
{
    uint parts;
};

[[vk::binding(0, 0)]] Texture2D<float4> what;
[[vk::binding(1, 0)]] [[vk::image_format("rgba32f")]] RWTexture2D<float4> gauge;
[[vk::push_constant]] Gauging gauging;

[shader("compute")]
[numthreads(1, 1, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 size;

    what.GetDimensions(size.x, size.y);

    float lowest = PAST_ANY;
    float highest = -PAST_ANY;
    float leastOverNothing = PAST_ANY;
    float together = 0.0;
    uint counted = 0;

    for (uint taken = 0; taken < A_SIDE * A_SIDE; taken++)
    {
        uint2 within = uint2(taken % A_SIDE, taken / A_SIDE);
        float4 found = what[uint2((float2(within) + 0.5) / float(A_SIDE) * float2(size))];
        float brightest = 0.0;

        for (uint part = 0; part < min(gauging.parts, 3); part++)
        {
            float value = found[part];

            if (!isfinite(value))
            {
                continue;
            }

            lowest = min(lowest, value);
            highest = max(highest, value);
            brightest = max(brightest, value);

            if (value > 0.0)
            {
                leastOverNothing = min(leastOverNothing, value);
            }
        }

        together += brightest;
        counted += brightest > 0.0 ? 1 : 0;
    }

    gauge[thread.xy] = float4(
        min(lowest, highest),
        max(lowest, highest),
        counted > 0 ? together / float(counted) : 1.0,
        min(leastOverNothing, max(highest, 1.0)));
}
