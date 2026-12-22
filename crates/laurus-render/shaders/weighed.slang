import shared.cloud;
import shared.haze;
import shared.overcast;
import shared.shape;
import shared.viewed;
import shared.world;

static const uint THREADS = 64;
static const uint SHADES_ACROSS = 32;
static const uint WAYS_AROUND = 8;
static const uint WAYS_UP = THREADS / WAYS_AROUND;
static const float SHARE_READ = 0.96;
static const float RADIANS_OF_A_LOOK = 0.4;

[[vk::binding(44, 0)]] RWTexture2D<float4> weighed;

groupshared float2 shades[THREADS];
groupshared float3 above[THREADS];
groupshared float3 below[THREADS];

float2 leftByTheShades(uint index)
{
    float2 sum = 0.0;

    for (uint one = index; one < SHADES_ACROSS * SHADES_ACROSS; one += THREADS)
    {
        float2 at = (float2(one % SHADES_ACROSS, one / SHADES_ACROSS) + 0.5) / float(SHADES_ACROSS);
        float whole = farShade.SampleLevel(
            repeated,
            float2(at.x, at.y * SHARE_READ / float(TILES_OF_SHADE)),
            0.0).x;

        sum += float2(exp(-whole), shareLetThrough(whole));
    }

    return sum / float(SHADES_ACROSS * SHADES_ACROSS);
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint index : SV_GroupIndex)
{
    float middle = frame.clouds.base + 0.5 * frame.clouds.thickness - frame.aboveTheSea;
    float climb = (float(index / WAYS_AROUND) + 0.5) / float(WAYS_UP);
    float around = (float(index % WAYS_AROUND) + 0.5) * 2.0 * PI / float(WAYS_AROUND);
    float out = sqrt(1.0 - climb * climb);
    float3 from = float3(0.0, middle, 0.0);
    float3 along = float3(out * cos(around), climb, out * sin(around));

    shades[index] = leftByTheShades(index);
    above[index] = skyFromAt(from, along, RADIANS_OF_A_LOOK) / float(THREADS);
    below[index] = skyFromAt(from, along * float3(1.0, -1.0, 1.0), RADIANS_OF_A_LOOK) / float(THREADS);

    GroupMemoryBarrierWithGroupSync();

    if (index != 0)
    {
        return;
    }

    float2 left = 0.0;
    float3 sky = 0.0;
    float3 ground = 0.0;

    for (uint one = 0; one < THREADS; one++)
    {
        left += shades[one];
        sky += above[one];
        ground += below[one];
    }

    weighed[uint2(0, 0)] = float4(left, 0.0, 0.0);
    weighed[uint2(1, 0)] = float4(sky, 1.0);
    weighed[uint2(2, 0)] = float4(ground, 1.0);
}
