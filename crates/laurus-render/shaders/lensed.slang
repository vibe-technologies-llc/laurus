import shared.aperture;

static const float LEAST_BLUR = 0.5;
static const float AS_WIDE_AS_HALF_THE_SIZE_TELLS_FROM = 3.0;
static const float AS_WIDE_AS_HALF_THE_SIZE_TELLS = 5.0;
static const float PIXELS_BETWEEN_RINGS = 2.0;
static const uint TAPS_OF_A_RING_CLOSE_BY = 6;
static const float LEAST_FOUND = 1e-3;
static const float HALF_PIXELS_ASIDE = 0.7;
static const float2 ASIDE[4] = { float2(-1.0, 0.0), float2(1.0, 0.0), float2(0.0, -1.0), float2(0.0, 1.0) };

struct Lensing
{
    uint2 size;
    uint2 narrow;
    Aperture aperture;
};

[[vk::binding(0, 0)]] Texture2D<float4> focused;
[[vk::binding(1, 0)]] Texture2D<float4> behind;
[[vk::binding(2, 0)]] Texture2D<float4> before;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] RWTexture2D<float4> lensed;
[[vk::push_constant]] Lensing lensing;

float3 spreadCloseBy(int2 pixel, float3 sharp, float own)
{
    float wide = abs(own);

    if (wide < LEAST_BLUR)
    {
        return sharp;
    }

    uint rings = max(uint(ceil(wide / PIXELS_BETWEEN_RINGS)), 2);
    float between = wide / float(rings);
    float4 sum = float4(sharp, 1.0) / (wide * wide);

    for (uint number = 1; number <= rings; number++)
    {
        uint taps = number * TAPS_OF_A_RING_CLOSE_BY;
        float distance = between * float(number);

        float step = A_WHOLE_TURN / float(taps);
        float2 turns = float2(cos(step), sin(step));
        float2 aside = float2(1.0, 0.0);

        for (uint tap = 0; tap < taps; tap++)
        {
            float rim = rimToward(lensing.aperture, own > 0.0 ? -aside : aside);
            float2 at = float2(pixel) + 0.5 + aside * distance * rim;
            float4 theirs = focused.SampleLevel(smooth, at / float2(lensing.size), 0.0);
            float reached = theirs.a > own ? min(abs(theirs.a), wide) : abs(theirs.a);
            float share = rim * rim * saturate((reached + between * 0.5 - distance) / between)
                / max(reached * reached, LEAST_BLUR * LEAST_BLUR);

            sum += float4(theirs.rgb, 1.0) * share;
            aside = float2(aside.x * turns.x - aside.y * turns.y, aside.x * turns.y + aside.y * turns.x);
        }
    }

    return sum.rgb / sum.a;
}

float4 smoothed(Texture2D<float4> spread, int2 pixel)
{
    float2 at = (float2(pixel) + 0.5) * 0.5;
    float4 sum = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        float2 from = at + ASIDE[tap] * HALF_PIXELS_ASIDE;

        sum += spread.SampleLevel(smooth, from / float2(lensing.narrow), 0.0);
    }

    return sum * 0.25;
}

float3 foundWide(float4 spread, float4 over, float3 sharp)
{
    if (spread.a > LEAST_FOUND)
    {
        return spread.rgb / spread.a;
    }

    return over.a > LEAST_FOUND ? over.rgb / over.a : sharp;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    int2 pixel = int2(thread.xy);

    if (any(thread.xy >= lensing.size))
    {
        return;
    }

    float4 here = focused[pixel];
    float own = here.a;
    float4 spread = smoothed(behind, pixel);
    float4 over = smoothed(before, pixel);
    float isWide = own > 0.0
        ? smoothstep(AS_WIDE_AS_HALF_THE_SIZE_TELLS_FROM, AS_WIDE_AS_HALF_THE_SIZE_TELLS, own)
        : isBefore(own * 0.5);

    float3 found = isWide < 1.0 ? spreadCloseBy(pixel, here.rgb, own) : float3(0.0);

    if (isWide > 0.0)
    {
        found = lerp(found, foundWide(spread, over, here.rgb), isWide);
    }

    lensed[pixel] = float4(found * (1.0 - over.a) + over.rgb, 1.0);
}
