import shared.chance;
import shared.smear;

static const float LEAST_TAPS = 5.0;
static const float SHARE_NEARER_FROM = 0.01;
static const float SHARE_NEARER_UP_TO = 0.04;
static const uint STREAM_OF_THE_SMEAR = 0x5ea2;
static const uint NEVER_SHAKEN = 0xffffffff;

struct Smearing
{
    uint2 size;
    uint frame;
    float pixelsBetweenTaps;
    float mostTaps;
};

[[vk::binding(0, 0)]] Texture2D<float4> light;
[[vk::binding(1, 0)]] Texture2D<float4> strode;
[[vk::binding(2, 0)]] Texture2D<float2> neared;
[[vk::binding(3, 0)]] SamplerState smooth;
[[vk::binding(4, 0)]] RWTexture2D<float4> smeared;
[[vk::push_constant]] Smearing smearing;

float tapsAlong(float long)
{
    return clamp(ceil(long / smearing.pixelsBetweenTaps) + 1.0, LEAST_TAPS, smearing.mostTaps);
}

int2 within(float2 at)
{
    return clamp(int2(floor(at)), int2(0), int2(smearing.size) - 1);
}

float3 lightAt(float2 at)
{
    return light.SampleLevel(smooth, at / float2(smearing.size), 0.0).rgb;
}

float isNearer(float theirs, float own)
{
    return smoothstep(SHARE_NEARER_FROM, SHARE_NEARER_UP_TO, (own - theirs) / own);
}

float3 passedHere(float2 at, float4 own, float shaken)
{
    float3 sharp = lightAt(at);
    float long = length(own.xy);

    if (long < SHORTEST_SMEAR)
    {
        return sharp;
    }

    float taps = tapsAlong(long);
    float4 sum = float4(sharp, 1.0) * 1e-3;

    for (float tap = 0.0; tap < taps; tap += 1.0)
    {
        float2 from = at + own.xy * ((tap + shaken) / taps - 0.5);
        float share = 1.0 - isNearer(strode[within(from)].z, own.z);

        sum += float4(lightAt(from), 1.0) * share;
    }

    return sum.rgb / sum.a;
}

float4 passedBefore(float2 at, float own, float2 longest, float shaken)
{
    float long = length(longest);
    float taps = tapsAlong(long);
    float2 along = longest / long;
    float4 sum = 0.0;

    for (float tap = 0.0; tap < taps; tap += 1.0)
    {
        float off = long * ((tap + shaken) / taps - 0.5);
        float2 from = at + along * off;
        float4 theirs = strode[within(from)];
        float reach = abs(dot(theirs.xy, along));

        if (reach < SHORTEST_SMEAR)
        {
            continue;
        }

        float covers = long / taps / reach;
        float share = saturate((reach * 0.5 - abs(off)) / max(long / taps, 1.0) + 0.5);

        sum += float4(lightAt(from), 1.0) * (isNearer(theirs.z, own) * share * covers);
    }

    return sum.a > 1.0 ? sum / sum.a : sum;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= smearing.size))
    {
        return;
    }

    float2 longest = neared[pixel / PIXELS_OF_A_TILE];

    if (length(longest) < SHORTEST_SMEAR)
    {
        smeared[pixel] = float4(light[pixel].rgb, 1.0);

        return;
    }

    float2 at = float2(pixel) + 0.5;
    float4 own = strode[pixel];
    Chance chance = Chance.of(pixel, smearing.frame, STREAM_OF_THE_SMEAR);
    float shaken = smearing.frame == NEVER_SHAKEN ? 0.5 : chance.one();
    float4 over = passedBefore(at, own.z, longest, shaken);

    smeared[pixel] = float4(passedHere(at, own, shaken) * (1.0 - over.a) + over.rgb, 1.0);
}
