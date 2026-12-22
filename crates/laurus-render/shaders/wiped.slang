import shared.buffered;
import shared.scattering;
import shared.shape;
import shared.viewed;

static const float KERNEL[3] = { 0.375, 0.25, 0.0625 };
static const float MOST_FRAMES = 32.0;
static const float SPARK = 4.0;
static const float ON_ONE_PANE = 0.98;
static const float AS_FAR = 0.04;
static const float FRAMES_BEFORE_IT_IS_SHARP = 8.0;
static const uint WIDEST_STEP_OVER_WHAT_IS_MIRRORED = 2;
static const float PARALLAX_FORGETS = 0.25;

struct Wiping
{
    uint step;
    uint remembers;
};

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(22, 0)]] Texture2D<float4> scatteredBefore;
[[vk::binding(23, 0)]] Texture2D<float4> mirroredBefore;
[[vk::binding(24, 0)]] Texture2D<float4> glass;
[[vk::binding(25, 0)]] Texture2D<float4> glassBefore;
[[vk::binding(26, 0)]] Texture2D<float4> glassMoved;
[[vk::binding(27, 0)]] RWTexture2D<float4> scatteredNow;
[[vk::binding(28, 0)]] RWTexture2D<float4> mirroredNow;
[[vk::push_constant]] Wiping wiping;

bool isOnThePane(int2 at, float4 pane)
{
    if (any(at < 0) || any(at >= int2(frame.size)))
    {
        return false;
    }

    float4 there = glass[at];

    return there.a > 0.0
        && abs(there.z - pane.z) < pane.z * AS_FAR
        && dot(unfolded(there.xy), unfolded(pane.xy)) > ON_ONE_PANE;
}

float4 remembered(Texture2D<float4> had, float2 at, float3 facing, float far)
{
    float2 was = at * float2(frame.sizeBefore) / float2(frame.size) - 0.5;
    int2 corner = int2(floor(was));
    float2 part = frac(was);
    float4 sum = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        int2 aside = int2(tap & 1, tap >> 1);
        int2 one = corner + aside;

        if (any(one < 0) || any(one >= int2(frame.sizeBefore)))
        {
            continue;
        }

        float4 there = glassBefore[one];

        if (there.a <= 0.0
            || abs(there.z - far) > far * AS_FAR
            || dot(unfolded(there.xy), facing) < ON_ONE_PANE)
        {
            continue;
        }

        float2 near = lerp(1.0 - part, part, float2(aside));
        float4 theirs = had[one];
        float share = theirs.a > 0.0 ? near.x * near.y : 0.0;

        sum += theirs * share;
        together += share;
    }

    return together > 0.01 ? float4(sum.rgb * (frame.exposure / frame.exposureBefore), sum.a) / together : float4(0.0);
}

float4 cameTo(Texture2D<float4> light, int2 pixel)
{
    return isTheOneOfFour(uint2(pixel)) ? light[pixel / 2] : float4(NOT_TRACED);
}

float metresMirroredAround(int2 pixel)
{
    int2 blocks = int2(frame.size + 1) / 2;
    float nearness = 0.0;
    float together = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            float metres = mirroredLight[clamp(pixel / 2 + int2(x, y), int2(0), blocks - 1)].a;

            if (metres > 0.0)
            {
                nearness += 1.0 / metres;
                together += 1.0;
            }
        }
    }

    return nearness > 0.0 ? together / nearness : 0.0;
}

float4 mixed(Texture2D<float4> light, int2 pixel, float4 pane, float4 past)
{
    float4 own = cameTo(light, pixel);
    float3 sum = 0.0;
    float bright = 0.0;
    float together = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = pixel + int2(x, y);

            if (!isOnThePane(at, pane))
            {
                continue;
            }

            float4 there = cameTo(light, at);

            if (there.a < 0.0)
            {
                continue;
            }

            sum += there.rgb;
            bright += luminance(there.rgb);
            together += 1.0;
        }
    }

    float3 mean = sum / max(together, 1.0);

    if (own.a < 0.0)
    {
        return past.a > 0.0 ? past : float4(mean, together > 0.0 ? 1.0 : 0.0);
    }

    float usual = max(bright / max(together, 1.0), luminance(past.rgb));

    own.rgb *= min(1.0, SPARK * usual / max(luminance(own.rgb), 1e-6));

    float frames = min(past.a + 1.0, MOST_FRAMES);

    return float4(lerp(past.rgb, own.rgb, 1.0 / frames), frames);
}

float2 whereTheMirroredWas(int2 pixel, float far, float distance, float2 fallback)
{
    float2 here = float2(pixel) + 0.5;
    float3 through = throughPixel(here - frame.jitter);
    float3 seen = through * far + normalize(through) * distance;
    float4 before = mul(frame.clipFromWorldBefore, float4(seen + frame.movedBy, 1.0));

    return before.w > 0.0
        ? (before.xy / before.w * 0.5 + 0.5) * float2(frame.size) + frame.jitter
        : fallback;
}

void remembers(int2 pixel, float4 pane)
{
    float2 here = float2(pixel) + 0.5;
    float4 moved = glassMoved[pixel];
    float4 scatteredPast = 0.0;
    float4 mirroredPast = 0.0;

    if (wiping.remembers != 0)
    {
        float3 facing = unfolded(pane.xy);
        float2 stood = here + moved.xy;
        float2 was = whereTheMirroredWas(pixel, pane.z, metresMirroredAround(pixel), stood);

        scatteredPast = remembered(scatteredBefore, stood, facing, moved.z);
        mirroredPast = remembered(mirroredBefore, was, facing, moved.z);
        mirroredPast.a = min(mirroredPast.a, MOST_FRAMES / (1.0 + PARALLAX_FORGETS * length(was - stood)));
    }

    scatteredNow[pixel] = toTheNearestHalf(mixed(scatteredLight, pixel, pane, scatteredPast));
    mirroredNow[pixel] = toTheNearestHalf(mixed(mirroredLight, pixel, pane, mirroredPast));
}

void widens(int2 pixel, float4 pane)
{
    int step = int(wiping.step);
    float4 scattered = scatteredLight[pixel];
    float4 mirrored = mirroredLight[pixel];
    float3 scatteredSum = 0.0;
    float3 mirroredSum = 0.0;
    float2 together = 0.0;
    float sharp = saturate(mirrored.a / FRAMES_BEFORE_IT_IS_SHARP);
    float nearby = 1.0 - sharp * (step > 1 ? 1.0 : 0.5);
    bool mixesMirrored = wiping.step <= WIDEST_STEP_OVER_WHAT_IS_MIRRORED;

    for (int y = -2; y <= 2; y++)
    {
        for (int x = -2; x <= 2; x++)
        {
            int2 at = pixel + int2(x, y) * step;

            if (!isOnThePane(at, pane))
            {
                continue;
            }

            bool isOwn = x == 0 && y == 0;
            float near = KERNEL[abs(x)] * KERNEL[abs(y)];
            float4 one = scatteredLight[at];
            float4 other = mirroredLight[at];
            float2 share = float2(
                one.a > 0.0 ? near : 0.0,
                other.a > 0.0 && (isOwn || mixesMirrored) ? (isOwn ? near : near * nearby) : 0.0);

            scatteredSum += one.rgb * share.x;
            mirroredSum += other.rgb * share.y;
            together += share;
        }
    }

    scatteredNow[pixel] = toTheNearestHalf(float4(scatteredSum / max(together.x, 1e-6), scattered.a));
    mirroredNow[pixel] = toTheNearestHalf(float4(mirroredSum / max(together.y, 1e-6), mirrored.a));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    int2 pixel = int2(thread.xy);

    if (any(pixel >= int2(frame.size)))
    {
        return;
    }

    float4 pane = glass[pixel];

    if (pane.a <= 0.0)
    {
        scatteredNow[pixel] = 0.0;
        mirroredNow[pixel] = 0.0;

        return;
    }

    if (wiping.step == 0)
    {
        remembers(pixel, pane);
    }
    else
    {
        widens(pixel, pane);
    }
}
