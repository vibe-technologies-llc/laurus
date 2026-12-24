import shared.harmonics;
import shared.haze;
import shared.overcast;
import shared.shape;
import shared.viewed;

static const uint THREADS = 64;
static const uint LOOKS_OF_A_THREAD = 32;
static const uint LOOKS = THREADS * LOOKS_OF_A_THREAD;
static const float GOLDEN_TURN = 2.39996323;
static const float HALFWAY = 0.5;
static const float RADIANS_OF_A_LOOK = 0.0783;

[[vk::binding(20, 0)]] RWStructuredBuffer<float4> harmonics;

groupshared float3 summed[THREADS][TERMS_OF_THE_SKY];

float3 lookingAlong(uint look)
{
    float height = 1.0 - (2.0 * float(look) + 1.0) / float(LOOKS);
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = GOLDEN_TURN * float(look);

    return float3(out * cos(around), height, out * sin(around));
}

float3 skySeenAlong(float3 along)
{
    float3 sky = skyFromAt(0.0, along, RADIANS_OF_A_LOOK);
    float3 seen = frame.clouds.there != 0 ? skyThroughTheClouds(0.0, along, sky, false, HALFWAY) : sky;

    return all(isfinite(seen)) ? max(seen, 0.0) : float3(0.0);
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint thread : SV_GroupIndex)
{
    float3 sums[TERMS_OF_THE_SKY];

    for (uint term = 0; term < TERMS_OF_THE_SKY; term++)
    {
        sums[term] = 0.0;
    }

    for (uint turn = 0; turn < LOOKS_OF_A_THREAD; turn++)
    {
        float3 along = lookingAlong(turn * THREADS + thread);
        float3 seen = skySeenAlong(along);
        Terms terms = Terms.toward(along);

        for (uint term = 0; term < TERMS; term++)
        {
            sums[term] += seen * terms.of[term];
        }

        sums[TERM_FROM_ABOVE] += seen * max(along.y, 0.0);
        sums[TERM_FROM_BELOW] += seen * max(-along.y, 0.0);
    }

    for (uint term = 0; term < TERMS_OF_THE_SKY; term++)
    {
        summed[thread][term] = sums[term];
    }

    GroupMemoryBarrierWithGroupSync();

    if (thread >= TERMS_OF_THE_SKY)
    {
        return;
    }

    float3 whole = 0.0;

    for (uint one = 0; one < THREADS; one++)
    {
        whole += summed[one][thread];
    }

    harmonics[thread] = float4(whole * (4.0 * PI / float(LOOKS)), 0.0);
}
