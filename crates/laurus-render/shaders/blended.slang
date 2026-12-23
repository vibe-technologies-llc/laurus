import shared.beside;
import shared.buffered;
import shared.leaning;
import shared.remembered;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.wire;
import shared.world;

static const float ALIKE = 0.85;
static const float AS_ROUGH = 0.1;
static const float MOST_FRAMES = 32.0;
static const float MOST_FRAMES_OF_WAVES = 8.0;
static const float FRAMES_BEFORE_TRUSTED = 4.0;
static const float SPARK = 3.0;
static const float MOST_OWED = 128.0;
static const float SPARK_BEHIND_GLASS = 5.0;
static const float AS_FAR = 0.02;
static const float LEAST_LEANING_TOLD = 0.0012;

struct Blending
{
    uint remembers;
};

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(25, 0)]] Texture2D<float4> scatteredBefore;
[[vk::binding(26, 0)]] Texture2D<float4> mirroredBefore;
[[vk::binding(27, 0)]] Texture2D<float4> momentsBefore;
[[vk::binding(28, 0)]] RWTexture2D<float4> scatteredNow;
[[vk::binding(29, 0)]] RWTexture2D<float4> mirroredNow;
[[vk::binding(30, 0)]] RWTexture2D<float4> moments;
[[vk::binding(31, 0)]] Texture2D<float4> wholeBefore;
[[vk::binding(19, 0)]] RWTexture2D<float4> whole;
[[vk::binding(17, 0)]] Texture2D<float4> leaned;
[[vk::push_constant]] Blending blending;

struct Past
{
    float4 scattered;
    float4 mirrored;
    float4 moments;
    float2 whole;
    float share;
};

struct Own
{
    float4 light;
    float mean;
    float square;
    float whole;
};

Own ownOf(Texture2D<float4> light, int2 pixel, bool isFilled, bool isWire, float usual, float spark)
{
    float4 plane = facing[pixel];
    float roughness = specular[pixel].a;
    float3 filled = 0.0;
    float together = 0.0;
    float farthest = 0.0;
    float beside = 0.0;
    float alongIt = 0.0;
    float ofIt = 0.0;
    float far = away[pixel];
    Own own;

    own.light = light[pixel];
    own.mean = 0.0;
    own.square = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = clamp(pixel + int2(x, y), int2(0), int2(frame.size) - 1);
            float4 there = light[at];
            float found = luminance(there.rgb);

            own.mean += found / 9.0;
            own.square += found * found / 9.0;
            beside += x == 0 && y == 0 ? 0.0 : found / 8.0;

            bool isAlike = abs(specular[at].a - roughness) < AS_ROUGH
                && dot(unfolded(facing[at].zw), unfolded(plane.zw)) > ALIKE;

            if (isWire && isAlike && any(at != pixel) && abs(away[at] - far) < AS_FAR * far)
            {
                alongIt += found;
                ofIt += 1.0;
            }

            if (there.a >= 0.0 && isAlike)
            {
                filled += there.rgb;
                farthest = max(farthest, there.a);
                together += 1.0;
            }
        }
    }

    if (isFilled && own.light.a < 0.0 && together > 0.0)
    {
        own.light = float4(filled / together, farthest);
    }

    usual = max(usual, alongIt / max(ofIt, 1.0));

    float expected = max(beside, usual);

    own.whole = luminance(own.light.rgb);

    if (expected > 0.0)
    {
        own.whole = min(own.whole, MOST_OWED * expected);
    }

    own.light.rgb *= min(1.0, spark * max(own.mean, usual) / max(luminance(own.light.rgb), 1e-6));

    return own;
}

Past pastAt(float2 was, float expected, float3 normal, bool isWire)
{
    Taps taps = tapsAt(was, expected, normal, isWire);
    Past past;

    past.scattered = 0.0;
    past.mirrored = 0.0;
    past.moments = 0.0;
    past.whole = 0.0;
    past.share = taps.together;

    for (uint tap = 0; tap < 4; tap++)
    {
        past.scattered += scatteredBefore[taps.at[tap]] * taps.shares[tap];
        past.mirrored += mirroredBefore[taps.at[tap]] * taps.shares[tap];
        past.moments += momentsBefore[taps.at[tap]] * taps.shares[tap];
        past.whole += wholeBefore[taps.at[tap]].rg * taps.shares[tap];
    }

    return past;
}

float mirrorsAlike(int2 pixelBefore, float3 normal, float roughness)
{
    float apart = 1.0 - saturate(dot(unfolded(facingBefore[pixelBefore].xy), normal));
    float width = roughness * roughness;

    return exp(-apart / max(width * width, LEAST_LEANING_TOLD));
}

Past pastBehind(float2 was, float expected, float3 plane, float3 normal, float roughness)
{
    Taps taps = tapsAt(was, expected, plane, false);
    Past past;

    past.scattered = 0.0;
    past.mirrored = 0.0;
    past.moments = 0.0;
    past.whole = 0.0;
    past.share = 0.0;

    if (taps.together <= 0.0)
    {
        return past;
    }

    for (uint tap = 0; tap < 4; tap++)
    {
        float share = taps.shares[tap] * mirrorsAlike(taps.at[tap], normal, roughness);

        past.mirrored += mirroredBefore[taps.at[tap]] * share;
        past.moments += momentsBefore[taps.at[tap]] * share;
        past.share += share;
    }

    past.mirrored /= max(past.share, 1e-6);
    past.moments /= max(past.share, 1e-6);

    return past;
}

float answeredAt(int2 pixel, Surface surface)
{
    if (surface.transmission > 0.0)
    {
        return 1.0;
    }

    Beside beside = Beside.at(pixel, 2.0);
    int2 blocks = (int2(frame.size) + 1) / 2;
    float4 sum = 0.0;

    for (int y = 0; y <= 1; y++)
    {
        for (int x = 0; x <= 1; x++)
        {
            int2 block = min(pixel / 2 + int2(x, y) * (pixel & 1), blocks - 1);

            sum += leaned[block] * (beside.isOneWith(standsFor(block)) + 1e-4);
        }
    }

    return answeredAgainstTheFlat(
        sum,
        unfolded(facing[pixel].xy),
        unfolded(facing[pixel].zw),
        surface.letsThrough);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float far = away[pixel];

    if (far <= 0.0)
    {
        scatteredNow[pixel] = 0.0;
        mirroredNow[pixel] = 0.0;
        moments[pixel] = 0.0;
        whole[pixel] = 0.0;

        return;
    }

    float4 turned = facing[pixel];
    float3 surfaceFacing = unfolded(turned.zw);
    float roughness = specular[pixel].a;
    bool isWire = isOfAWire(int2(pixel));
    float4 moved = motion[pixel];
    float2 here = float2(pixel) + 0.5;
    Past past;

    past.share = 0.0;
    past.scattered = 0.0;
    past.mirrored = 0.0;
    past.moments = 0.0;
    past.whole = 0.0;

    if (blending.remembers != 0)
    {
        past = pastAt(here + moved.xy, moved.z, surfaceFacing, isWire);
    }

    Surface surface;

    surface.transmitsAs(diffuse[pixel].a);

    bool isWaved = surface.waved;
    float most = isWaved ? MOST_FRAMES_OF_WAVES : MOST_FRAMES;
    float framesScattered = past.share > 0.0 ? past.moments.z : 0.0;
    float framesMirrored = past.share > 0.0 ? past.moments.w : 0.0;

    float answered = answeredAt(int2(pixel), surface);
    float rescaled = frame.exposure / frame.exposureBefore;
    Own ownScattered = ownOf(
        scatteredLight,
        int2(pixel),
        framesScattered <= 0.0,
        isWire,
        luminance(past.scattered.rgb) * rescaled * answered,
        SPARK);
    Own ownMirrored = ownOf(
        mirroredLight,
        int2(pixel),
        framesMirrored <= 0.0 || surface.transmission == 0.0 || isWaved,
        isWire,
        luminance(past.mirrored.rgb) * rescaled,
        roughness < SMOOTH_AS_A_MIRROR && surface.transmission > 0.0 ? SPARK_BEHIND_GLASS : SPARK);
    ownScattered.light.rgb /= answered;
    ownScattered.mean /= answered;
    ownScattered.square /= answered * answered;
    ownScattered.whole /= answered;

    float4 scattered = ownScattered.light;
    float4 mirrored = ownMirrored.light;
    float2 means = float2(ownScattered.mean, ownMirrored.mean);
    float2 squares = float2(ownScattered.square, ownMirrored.square);
    float4 mirroredPast = past.mirrored;

    if (blending.remembers != 0 && roughness < SMOOTH_AS_A_MIRROR && past.share > 0.0)
    {
        float3 through = throughPixel(here - frame.jitter);
        float3 along = normalize(through);
        float3 seen = through * far + along * (max(mirrored.a, 0.0) * (1.0 - roughness / SMOOTH_AS_A_MIRROR));
        float4 before = mul(frame.clipFromWorldBefore, float4(seen + frame.movedBy, 1.0));
        float2 was = (before.xy / max(before.w, 1e-6) * 0.5 + 0.5) * float2(frame.size) + frame.jitter;
        float parallax = length(was - (here + moved.xy));
        Past behind = pastBehind(was, moved.z, surfaceFacing, unfolded(turned.xy), roughness);


        mirroredPast = lerp(mirroredPast, behind.mirrored, behind.share);
        framesMirrored = min(
            lerp(framesMirrored, behind.moments.w, behind.share),
            MOST_FRAMES / (1.0 + parallax * lerp(4.0, 0.25, behind.share)));
    }

    bool nothingScattered = scattered.a < 0.0 && framesScattered > 0.0;

    framesScattered = min(framesScattered + (nothingScattered ? 0.0 : 1.0), most);

    bool nothingMirrored = mirrored.a < 0.0 && framesMirrored > 0.0;

    framesMirrored = min(framesMirrored + (nothingMirrored ? 0.0 : 1.0), most);

    float2 shares = 1.0 / float2(framesScattered, framesMirrored);

    shares.x = nothingScattered ? 0.0 : shares.x;
    shares.y = nothingMirrored ? 0.0 : shares.y;

    float2 bright = float2(luminance(scattered.rgb), luminance(mirrored.rgb));
    float4 heldBefore = past.moments;

    float3 scatteredMean = lerp(past.scattered.rgb * rescaled, scattered.rgb, shares.x);
    float3 mirroredMean = lerp(mirroredPast.rgb * rescaled, mirrored.rgb, shares.y);
    float2 firsts = float2(luminance(scatteredMean), luminance(mirroredMean));
    float2 rootsBefore = heldBefore.xy * rescaled;
    float2 seconds = lerp(rootsBefore * rootsBefore, bright * bright, shares);
    float2 overTime = max(seconds - firsts * firsts, 0.0);
    float2 around = max(squares - means * means, 0.0);
    float2 trusted = saturate(float2(framesScattered, framesMirrored) / FRAMES_BEFORE_TRUSTED);
    float2 variance = lerp(max(around, overTime), overTime, trusted * trusted) * shares * 2.0;

    float2 deviation = sqrt(variance);
    float2 came = lerp(past.whole * rescaled, float2(ownScattered.whole, ownMirrored.whole), shares);

    scatteredNow[pixel] = toTheNearestHalf(float4(sound(scatteredMean, MOST_LIGHT), min(deviation.x, MOST_LIGHT)));
    mirroredNow[pixel] = toTheNearestHalf(float4(sound(mirroredMean, MOST_LIGHT), min(deviation.y, MOST_LIGHT)));
    moments[pixel] = toTheNearestHalf(float4(sqrt(seconds), framesScattered, framesMirrored));
    whole[pixel] = toTheNearestHalf(float4(min(came, MOST_LIGHT), answered, 0.0));
}
