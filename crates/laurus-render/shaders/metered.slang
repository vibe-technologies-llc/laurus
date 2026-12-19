import generated.colour;

static const uint BINS = 128;
static const uint ACROSS = 256;
static const uint DOWN = 144;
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
};

[[vk::binding(0, 0)]] Texture2D<float4> light;
[[vk::binding(1, 0)]] Texture2D<float4> had;
[[vk::binding(2, 0)]] RWTexture2D<float4> metered;
[[vk::push_constant]] Metering metering;

groupshared Atomic<uint> bins[BINS];

float stopsIn(uint bin)
{
    return DARKEST + (float(bin) + 0.5) * STOPS_HELD / float(BINS);
}

float averaged()
{
    float seen = 0.0;

    for (uint bin = 0; bin < BINS; bin++)
    {
        seen += float(bins[bin].load());
    }

    float passing = seen * SHARE_TOO_DARK;
    float left = seen * (1.0 - SHARE_TOO_DARK - SHARE_TOO_BRIGHT);
    float counted = 0.0;
    float together = 0.0;
    float brightest = DARKEST;

    for (uint bin = 0; bin < BINS; bin++)
    {
        float held = float(bins[bin].load());
        float passed = min(held, passing);

        passing -= passed;
        held = min(held - passed, left);
        left -= held;
        counted += held;
        together += held * stopsIn(bin);
        brightest = held > 0.0 ? stopsIn(bin) : brightest;
    }

    return counted > 0.0
        ? max(together / counted, brightest - MOST_STOPS_OVER_THE_AVERAGE)
        : 0.0;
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
    }

    GroupMemoryBarrierWithGroupSync();

    for (uint sample = index; sample < ACROSS * DOWN; sample += THREADS)
    {
        float2 at = (float2(sample % ACROSS, sample / ACROSS) + 0.5) / float2(ACROSS, DOWN);
        float found = dot(light[uint2(at * float2(metering.size))].rgb, WORKING_LUMINANCE);
        float stops = clamp(log2(max(found, 1e-12)), DARKEST, DARKEST + STOPS_HELD);

        bins[min(uint((stops - DARKEST) / STOPS_HELD * float(BINS)), BINS - 1)].add(1);
    }

    GroupMemoryBarrierWithGroupSync();

    if (index != 0)
    {
        return;
    }

    float average = averaged();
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
    float before = log2(max(had[uint2(0, 0)].r, 1e-12)) + log2(metering.exposureBefore / metering.exposure);

    metered[uint2(0, 0)] = exp2(metering.share >= 1.0 ? wanted : lerp(before, wanted, metering.share));
}
