import generated.colour;

static const uint BINS = 128;
static const uint ACROSS = 256;
static const uint DOWN = 144;
static const uint SAMPLES = ACROSS * DOWN;
static const uint THREADS = 256;
static const float DARKEST = -24.0;
static const float STOPS_HELD = 40.0;
static const float SHARE_TOO_DARK = 0.45;
static const float SHARE_TOO_BRIGHT = 0.05;
static const float MOST_STOPS_OVER_THE_AVERAGE = 6.0;
static const float SEEN_AS_MIDDLE_GREY = 0.104;
static const float NITS_OF_STOP_ZERO = 0.125;
static const float DIM_BELOW = 9.0;
static const float DIMMED_FOR_EACH_STOP = 0.14;
static const float STOPS_A_CLOUD_IS_OVER_THE_REST = 2.5;
static const float SHARE_THAT_IS_HEEDED = 0.1;
static const float HIGHEST_STOP = 17.0;

struct Metering
{
    uint2 size;
    float exposure;
    float exposureBefore;
    float brighter;
    float lowestStop;
    float share;
    uint held;
    uint cloudy;
    uint isMadeWhole;
    uint settled;
};

[[vk::binding(0, 0)]] Texture2D<float4> light;
[[vk::binding(1, 0)]] Texture2D<float4> had;
[[vk::binding(2, 0)]] RWTexture2D<float4> metered;
[[vk::binding(3, 0)]] Texture2D<float4> clouds;
[[vk::push_constant]] Metering metering;

groupshared Atomic<uint> bins[BINS];
groupshared Atomic<uint> binsOfClouds[BINS];

float heldIn(uint bin, bool ofClouds)
{
    return float(ofClouds ? binsOfClouds[bin].load() : bins[bin].load());
}

float stopsIn(uint bin)
{
    return DARKEST + (float(bin) + 0.5) * STOPS_HELD / float(BINS);
}

float averaged(float seen, bool ofClouds)
{
    float passing = seen * SHARE_TOO_DARK;
    float left = seen * (1.0 - SHARE_TOO_DARK - SHARE_TOO_BRIGHT);
    float counted = 0.0;
    float together = 0.0;
    float brightest = DARKEST;

    [loop]
    for (uint bin = 0; bin < BINS; bin++)
    {
        float there = heldIn(bin, ofClouds);
        float passed = min(there, passing);

        passing -= passed;
        there = min(there - passed, left);
        left -= there;
        counted += there;
        together += there * stopsIn(bin);
        brightest = there > 0.0 ? stopsIn(bin) : brightest;
    }

    return counted > 0.0
        ? max(together / counted, brightest - MOST_STOPS_OVER_THE_AVERAGE)
        : 0.0;
}

float countedOfClouds()
{
    float counted = 0.0;

    [loop]
    for (uint bin = 0; bin < BINS; bin++)
    {
        counted += heldIn(bin, true);
    }

    return counted;
}

float averagedBesideTheClouds(float rest, float cloudy)
{
    float clouds = averaged(cloudy, true) - STOPS_A_CLOUD_IS_OVER_THE_REST;
    float share = 1.0 - cloudy / float(SAMPLES);

    return max(clouds, lerp(clouds, rest, saturate(share / SHARE_THAT_IS_HEEDED)));
}

bool isOfACloud(float2 at)
{
    uint2 size;

    clouds.GetDimensions(size.x, size.y);

    float passed = clouds[uint2(at * float2(size))].a;

    return passed >= 0.0 && passed < 0.5;
}

[shader("compute")]
[numthreads(16, 16, 1)]
void computeMain(uint index : SV_GroupIndex)
{
    if (metering.held != 0)
    {
        if (index == 0)
        {
            metered[uint2(0, 0)] = 1.0;
        }

        return;
    }

    if (index < BINS)
    {
        bins[index].store(0);
        binsOfClouds[index].store(0);
    }

    GroupMemoryBarrierWithGroupSync();

    for (uint sample = index; sample < SAMPLES; sample += THREADS)
    {
        float2 at = (float2(sample % ACROSS, sample / ACROSS) + 0.5) / float2(ACROSS, DOWN);
        float found = dot(light[uint2(at * float2(metering.size))].rgb, WORKING_LUMINANCE);
        float stops = clamp(log2(max(found, 1e-12)), DARKEST, DARKEST + STOPS_HELD);

        uint bin = min(uint((stops - DARKEST) / STOPS_HELD * float(BINS)), BINS - 1);

        if (metering.cloudy != 0 && isOfACloud(at))
        {
            binsOfClouds[bin].add(1);
        }
        else
        {
            bins[bin].add(1);
        }
    }

    GroupMemoryBarrierWithGroupSync();

    if (index != 0)
    {
        return;
    }

    float cloudy = metering.cloudy != 0 ? countedOfClouds() : 0.0;
    float average = averaged(float(SAMPLES) - cloudy, false);

    if (cloudy > 0.0)
    {
        average = averagedBesideTheClouds(average, cloudy);
    }

    float scene = clamp(
        average - log2(metering.exposure * NITS_OF_STOP_ZERO),
        metering.lowestStop,
        HIGHEST_STOP);
    float dimmed = max(DIM_BELOW - scene, 0.0) * DIMMED_FOR_EACH_STOP;
    float wanted = log2(SEEN_AS_MIDDLE_GREY)
        - log2(metering.exposure * NITS_OF_STOP_ZERO)
        - scene
        - dimmed
        + metering.brighter;
    float2 before = log2(max(had[uint2(0, 0)].rg, 1e-12)) + log2(metering.exposureBefore / metering.exposure);
    float now = metering.share >= 1.0 ? wanted : lerp(before.r, wanted, metering.share);

    float asItBegan = metering.settled == 0 ? before.r : before.g;

    metered[uint2(0, 0)] = float4(exp2(float2(now, metering.isMadeWhole != 0 ? now : asItBegan)), 0.0, 1.0);
}
