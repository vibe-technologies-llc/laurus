import shared.uneven;

static const int FEWEST = 8;
static const float EVENED = 4.8;

[[vk::binding(44, 0)]] RWTexture2D<float2> made;

float rolling(float2 at, uint number)
{
    float sum = 0.0;
    float share = 1.0;

    for (uint octave = 0; octave < 4; octave++)
    {
        int every = FEWEST << octave;

        sum += rollingAt(float3(at.x, 0.0, at.y) * float(every) + float3(0.0, 0.5, 0.0), int3(every, 1, every), number + octave) * share;
        share *= 0.45;
    }

    return sum * EVENED;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 size;

    made.GetDimensions(size.x, size.y);

    if (any(thread.xy >= size))
    {
        return;
    }

    float2 at = (float2(thread.xy) + 0.5) / float2(size);

    made[thread.xy] = float2(rolling(at, 41), rolling(at, 71));
}
