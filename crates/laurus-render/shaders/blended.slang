import shared.buffered;
import shared.remembered;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const float ALIKE = 0.85;
static const float AS_ROUGH = 0.1;
static const float MOST_FRAMES = 32.0;
static const float MOST_FRAMES_OF_WAVES = 8.0;
static const float FRAMES_BEFORE_TRUSTED = 4.0;
static const float SPARK = 5.0;
static const float DIMMEST_SPARK = 25.0;
static const float STANDS_OUT = 1.2;
static const float LEAST_BESIDE = 4.0;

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
[[vk::binding(31, 0)]] Texture2D<float4> metered;
[[vk::push_constant]] Blending blending;

struct Past
{
    float4 scattered;
    float4 mirrored;
    float4 moments;
    float share;
};

struct Own
{
    float4 light;
    float mean;
    float square;
    float brightestBeside;
    float beside;
};

Own ownOf(Texture2D<float4> light, int2 pixel, bool isFilled, float usual)
{
    float4 plane = facing[pixel];
    float roughness = specular[pixel].a;
    float3 filled = 0.0;
    float together = 0.0;
    float farthest = 0.0;
    float2 hottest = 0.0;
    float ordinary = 0.0;
    Own own;

    own.light = light[pixel];
    own.mean = 0.0;
    own.square = 0.0;
    own.brightestBeside = 0.0;
    own.beside = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = clamp(pixel + int2(x, y), int2(0), int2(frame.size) - 1);
            float4 there = light[at];
            float found = luminance(there.rgb);

            own.mean += found / 9.0;
            own.square += found * found / 9.0;

            bool isOfTheSurface = abs(specular[at].a - roughness) < AS_ROUGH
                && dot(unfolded(facing[at].zw), unfolded(plane.zw)) > ALIKE;

            if (isOfTheSurface && any(int2(x, y) != 0))
            {
                hottest = float2(max(hottest.x, found), clamp(found, hottest.y, hottest.x));
                ordinary += found;
                own.beside += 1.0;
            }

            if (there.a >= 0.0 && isOfTheSurface)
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

    ordinary = max(ordinary - hottest.x - hottest.y, 0.0) / max(own.beside - 2.0, 1.0);
    own.brightestBeside = hottest.x;

    float shown = shownBy(metered[uint2(0, 0)].r);
    float most = max(SPARK * max(ordinary, usual), DIMMEST_SPARK / max(shown, 1e-6));
    float brightness = luminance(own.light.rgb);

    own.light.rgb *= own.beside >= LEAST_BESIDE && brightness > most ? most / brightness : 1.0;

    return own;
}

Past pastAt(float2 was, float expected, float3 normal)
{
    Taps taps = tapsAt(was, expected, normal);
    Past past;

    past.scattered = 0.0;
    past.mirrored = 0.0;
    past.moments = 0.0;
    past.share = taps.together;

    for (uint tap = 0; tap < 4; tap++)
    {
        past.scattered += scatteredBefore[taps.at[tap]] * taps.shares[tap];
        past.mirrored += mirroredBefore[taps.at[tap]] * taps.shares[tap];
        past.moments += momentsBefore[taps.at[tap]] * taps.shares[tap];
    }

    return past;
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

        return;
    }

    float4 turned = facing[pixel];
    float3 surfaceFacing = unfolded(turned.zw);
    float roughness = specular[pixel].a;
    float4 moved = motion[pixel];
    float2 here = float2(pixel) + 0.5;
    Past past;

    past.share = 0.0;
    past.scattered = 0.0;
    past.mirrored = 0.0;
    past.moments = 0.0;

    if (blending.remembers != 0)
    {
        past = pastAt(here + moved.xy, moved.z, surfaceFacing);
    }

    Surface surface;

    surface.transmitsAs(diffuse[pixel].a);

    bool isWaved = surface.waved;
    float most = isWaved ? MOST_FRAMES_OF_WAVES : MOST_FRAMES;
    float framesScattered = past.share > 0.0 ? past.moments.z : 0.0;
    float framesMirrored = past.share > 0.0 ? past.moments.w : 0.0;

    float rescaled = frame.exposure / frame.exposureBefore;
    Own ownScattered = ownOf(
        scatteredLight,
        int2(pixel),
        framesScattered <= 0.0,
        luminance(past.scattered.rgb) * rescaled);
    Own ownMirrored = ownOf(
        mirroredLight,
        int2(pixel),
        framesMirrored <= 0.0 || surface.transmission == 0.0 || isWaved,
        luminance(past.mirrored.rgb) * rescaled);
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
        Past behind = pastAt(was, moved.z, surfaceFacing);

        if (behind.share > 0.0)
        {
            mirroredPast = behind.mirrored;
            framesMirrored = behind.moments.w;
        }

        framesMirrored = min(
            framesMirrored,
            MOST_FRAMES / (1.0 + parallax * (behind.share > 0.0 ? 0.25 : 4.0)));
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

    float2 beside = float2(ownScattered.brightestBeside, ownMirrored.brightestBeside);
    float2 deviation = max(sqrt(variance), 1e-6);
    bool2 isSpark = ownScattered.beside >= LEAST_BESIDE
        && firsts > beside * STANDS_OUT
        && bool2(true, roughness > SMOOTH_AS_A_MIRROR);

    deviation = max(deviation, select(isSpark, firsts - beside, 0.0)) * select(isSpark, -1.0, 1.0);

    scatteredNow[pixel] = toTheNearestHalf(float4(sound(scatteredMean, MOST_LIGHT), clamp(deviation.x, -MOST_LIGHT, MOST_LIGHT)));
    mirroredNow[pixel] = toTheNearestHalf(float4(sound(mirroredMean, MOST_LIGHT), clamp(deviation.y, -MOST_LIGHT, MOST_LIGHT)));
    moments[pixel] = toTheNearestHalf(float4(sqrt(seconds), framesScattered, framesMirrored));
}
