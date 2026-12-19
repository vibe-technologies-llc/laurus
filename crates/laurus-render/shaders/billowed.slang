import shared.cloud;
import shared.uneven;

static const int3 FEWEST = int3(4, 2, 4);
static const float ROLLS_BY = 1.6;
static const float BULGES_BY = 1.6;
static const float LEAST_BULGE = 0.25;
static const float FRAYS_BY = 2.0;

[[vk::binding(44, 0)]] RWTexture2D<float2> made;

float bulging(float3 at, int3 fewest, uint number)
{
    return bulgingAt(at * float3(fewest), fewest, number) * 0.625
        + bulgingAt(at * float3(fewest * 2), fewest * 2, number + 1) * 0.25
        + bulgingAt(at * float3(fewest * 4), fewest * 4, number + 2) * 0.125;
}

float rolling(float3 at)
{
    float sum = 0.0;
    float share = 0.5;

    for (uint octave = 0; octave < 4; octave++)
    {
        int3 every = FEWEST << octave;

        sum += rollingAt(at * float3(every), every, 17 + octave) * share;
        share *= 0.5;
    }

    return sum;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint across = ACROSS_A_HELD_SLICE * SLICES_IN_A_ROW;

    if (any(thread.xy >= across))
    {
        return;
    }

    uint2 tile = thread.xy / ACROSS_A_HELD_SLICE;
    uint2 within = (thread.xy % ACROSS_A_HELD_SLICE + ACROSS_A_SLICE - 1) % ACROSS_A_SLICE;
    uint slice = tile.y * SLICES_IN_A_ROW + tile.x;
    float2 aside = (float2(within) + 0.5) / float(ACROSS_A_SLICE);
    float3 at = float3(aside.x, (float(slice) + 0.5) / float(SLICES_OF_BILLOWS), aside.y);
    float round = saturate((bulging(at, FEWEST, 3) - LEAST_BULGE) * BULGES_BY);
    float rolled = saturate(0.5 + rolling(at) * ROLLS_BY);
    float fine = saturate((bulging(at, FEWEST * 2, 9) - LEAST_BULGE) * FRAYS_BY);

    made[thread.xy] = float2(saturate(lerp(round, 1.0, rolled * 0.5)), 1.0 - fine);
}
