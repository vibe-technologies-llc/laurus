import shared.buffered;
import shared.fog;
import shared.haze;
import shared.scattering;
import shared.viewed;

static const float MOST_FRAMES_STRAIGHT = 24.0;
static const float MOST_FRAMES_AROUND = 48.0;
static const float ALIKE = 12.0;
static const float LEAST_TOGETHER = 0.01;
static const float LEAST_FRAMES = 4.0;
static const float FORGOTTEN_FOR_EACH_PIXEL_ASTRAY = 4.0;
static const float MOST_CHANGED = 0.2;

struct Drifting
{
    uint remembers;
};

[[vk::binding(16, 0)]] Texture2D<float> awayBefore;
[[vk::binding(20, 0)]] Texture2D<float4> straight;
[[vk::binding(21, 0)]] Texture2D<float4> around;
[[vk::binding(22, 0)]] Texture2D<float4> straightBefore;
[[vk::binding(23, 0)]] Texture2D<float4> aroundBefore;
[[vk::binding(24, 0)]] RWTexture2D<float4> straightNow;
[[vk::binding(25, 0)]] RWTexture2D<float4> aroundNow;
[[vk::binding(26, 0)]] Texture2D<float> fogShare;
[[vk::push_constant]] Drifting drifting;

struct Past
{
    float4 straight;
    float4 around;
};

float4 clipBefore(uint2 thread, float far)
{
    float3 along = normalize(throughPixel(float2(thread * 2 + 1)));

    return mul(frame.clipFromWorldBefore, float4(along * far + frame.movedBy, 1.0));
}

float stillHeeded(uint2 thread, float middle, float far)
{
    uint2 size;

    straightBefore.GetDimensions(size.x, size.y);

    float4 one = clipBefore(thread, middle);
    float4 other = clipBefore(thread, max(far, middle));
    float2 aside = (one.xy / max(one.w, 1e-6) - other.xy / max(other.w, 1e-6)) * 0.5 * float2(size);

    return 1.0 / (1.0 + FORGOTTEN_FOR_EACH_PIXEL_ASTRAY * length(aside));
}

Past recalled(uint2 thread, float middle, float share)
{
    float3 along = normalize(throughPixel(float2(thread * 2 + 1)));
    float4 clip = clipBefore(thread, middle);

    Past past;

    past.straight = 0.0;
    past.around = 0.0;

    if (clip.w <= 0.0)
    {
        return past;
    }

    uint2 size;

    straightBefore.GetDimensions(size.x, size.y);

    float2 was = (clip.xy / clip.w * 0.5 + 0.5) * float2(size);
    int2 corner = int2(floor(was - 0.5));
    float2 part = frac(was - 0.5);
    float together = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        int2 aside = int2(tap & 1, tap >> 1);
        int2 at = corner + aside;

        if (any(at < 0) || any(at >= int2(size)))
        {
            continue;
        }

        float2 near = lerp(1.0 - part, part, float2(aside));
        uint2 pixel = min(uint2(at) * 2, frame.sizeBefore - 1);
        float before = awayBefore[pixel];
        float theirs = 1.0 - clearOver(0.0, along, before > 0.0 ? before : metresOfNothing(0.0, along));
        float weight = near.x * near.y * (abs(theirs - share) < MOST_CHANGED * max(theirs, share) ? 1.0 : 0.0);

        past.straight += straightBefore[at] * weight;
        past.around += aroundBefore[at] * weight;
        together += weight;
    }

    float each = together > LEAST_TOGETHER ? 1.0 / together : 0.0;

    past.straight *= each;
    past.around *= each;

    return past;
}

float4 blended(float4 past, float3 now, float most)
{
    float frames = min(past.a + 1.0, most);

    return toTheNearestHalf(float4(lerp(past.rgb, now, 1.0 / frames), frames));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    int2 size;

    straight.GetDimensions(size.x, size.y);

    if (any(int2(thread.xy) >= size))
    {
        return;
    }

    uint2 pixel = pixelWhoseFogIsMet(thread.xy);
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float far = metresTo(pixel, through);
    float share = fogShare[thread.xy];

    if (share <= 0.0)
    {
        straightNow[thread.xy] = 0.0;
        aroundNow[thread.xy] = 0.0;

        return;
    }

    float3 straightSum = 0.0;
    float3 aroundSum = 0.0;
    float together = 0.0;
    float aroundTogether = 0.0;
    float shining = 0.0;
    float shiningFrom = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = clamp(int2(thread.xy) + int2(x, y), int2(0), size - 1);
            float theirs = fogShare[at];
            float weight = theirs > 0.0 ? exp(-ALIKE * abs(theirs - share)) : 0.0;

            float4 lit = straight[at];
            float bright = luminance(lit.rgb) * weight;

            shining += bright;
            shiningFrom += bright * lit.a;
            straightSum += lit.rgb * weight;
            together += weight;

            float4 returned = around[at];
            float counted = returned.a > 0.0 ? float(TURNS_AROUND_THE_FOG) * weight : 0.0;

            aroundSum += returned.rgb * returned.a * weight;
            aroundTogether += counted;
        }
    }

    Past past;
    float heeded = 1.0;

    past.straight = 0.0;
    past.around = 0.0;

    if (drifting.remembers != 0)
    {
        float rescaled = frame.exposure / frame.exposureBefore;

        float from = shining > 0.0
            ? shiningFrom / shining
            : metInTheMiddle(0.0, normalize(through), far).far;

        past = recalled(thread.xy, from, share);
        heeded = stillHeeded(thread.xy, from, far);
        past.straight.rgb *= rescaled;
        past.around.rgb *= rescaled;
    }

    float each = 1.0 / max(together, 1e-6);

    straightNow[thread.xy] = blended(past.straight, straightSum * each, max(MOST_FRAMES_STRAIGHT * heeded, LEAST_FRAMES));
    aroundNow[thread.xy] = aroundTogether > 0.0
        ? blended(past.around, aroundSum / aroundTogether, max(MOST_FRAMES_AROUND * heeded, LEAST_FRAMES))
        : past.around;
}
