import shared.buffered;
import shared.chance;
import shared.drawing;
import shared.gazing;
import shared.glanced;
import shared.haze;
import shared.lighting;
import shared.mapped;
import shared.scattering;
import shared.shape;
import shared.shedding;
import shared.viewed;
import shared.world;

static const uint PANES_FOLLOWED_THROUGH = 3;
static const uint LAMPS_WEIGHED = 1;
static const uint LIGHTS_WEIGHED = 4;
static const float LEAST_ROUGH_TO_THE_LAMPS = 0.4;
static const float WHOLLY_ANSWERED = 0.999;
static const float PIXELS_ASTRAY = 2.0;
static const float METRES_ASTRAY = 0.01;
static const float SHARE_OF_THE_WAY_ASTRAY = 0.1;

[[vk::binding(20, 0)]] RWTexture2D<float4> mirrored;
[[vk::binding(73, 0)]] Texture2D<float4> lit;
[[vk::binding(74, 0)]] Texture2D<float4> glimpsed;

struct InAMirror : IMetByAGaze
{
    Stands stands;
    float density;
    bool asksWhatGlows;

    static InAMirror toward(Mirror mirror, float3 toward)
    {
        InAMirror met;

        met.stands = mirror.surface.stands();
        met.density = mirror.densityToward(toward);
        met.asksWhatGlows = mirror.asksWhatGlows();

        return met;
    }

    float3 skyFrom(float3 from, float3 along, inout Chance chance)
    {
        return skySeenFrom(from, along, skyFromAt(from, along, frame.angleOfAPixel));
    }

    Known knownAt(Reached reached, float3 along, Material material)
    {
        if (asksWhatGlows && any(material.glow > 0.0))
        {
            return Known.nothing();
        }

        float3 at = onTheScreen(reached.place);

        if (at.z <= 0.0 || any(at.xy < 0.0) || any(at.xy >= float2(frame.size)))
        {
            return Known.nothing();
        }

        uint2 pixel = uint2(at.xy);
        float far = away[pixel];
        float ahead = 1.0 / at.z;
        float3 outward = unfolded(facing[pixel].zw);
        float3 seen = throughPixel(float2(pixel) + 0.5 - frame.jitter) * far;
        float astray = far * frame.angleOfAPixel * PIXELS_ASTRAY + METRES_ASTRAY;

        if (far <= 0.0
            || abs(far - ahead) > far * SHARE_OF_THE_WAY_ASTRAY
            || abs(dot(reached.place - seen, outward)) > astray
            || dot(outward, along) > 0.0)
        {
            return Known.nothing();
        }

        Known known;

        known.light = lit[pixel].rgb;
        known.share = shareInTheMiddle(at.xy);

        return known;
    }

    float3 fogOfTheLampsAlong(float3 from, float3 along, float reach, float width, inout Chance chance)
    {
        return sound(arrivingAlongTheFogByALamp(from, along, reach, width, chance), MOST_LIGHT);
    }

    float glowLeftToIt(Instance instance, Triangle triangle, uint number, float3 along, float far)
    {
        if (!asksWhatGlows || instance.firstLight == NO_LIGHT)
        {
            return 1.0;
        }

        float3 corner = placed(instance.worldFromGrid, triangle.corners[0].position);
        float3 spanned = cross(
            placed(instance.worldFromGrid, triangle.corners[1].position) - corner,
            placed(instance.worldFromGrid, triangle.corners[2].position) - corner);

        return heededAsFound(density, densityOfASpotOn(spanned, along, far), instance, number, stands);
    }

    float3 lightOn(Filling filling, Surface surface, Lobes lobes, float far, inout Chance chance)
    {
        Surface dulled = surface;

        dulled.roughness = max(surface.roughness, LEAST_ROUGH_TO_THE_LAMPS);
        dulled.isDulledTo(LEAST_ROUGH_TO_THE_LAMPS);

        return filling.passedDownTo(surface.place)
            * arrivingByTheLightsAlone(
                dulled,
                lobesOf(dulled, lobes.from),
                frame.angleOfAPixel * far,
                LAMPS_WEIGHED,
                chance)
            + fromAround(surface, lobes, far).light;
    }
};

float leftPastItsReach(Lamp lamp, float far)
{
    float brightest = max(lamp.candela.r, max(lamp.candela.g, lamp.candela.b));
    float past = min(far * far * shining.leastLightOfALamp / max(brightest, 1e-20), 1.0);
    float within = 1.0 - past * past;

    return 1.0 - within * within;
}

float3 litByWhatGlows(Mirror mirror, float wide, inout Chance chance)
{
    Surface surface = mirror.surface;
    Stands stands = surface.stands();
    Catching catching = Catching.onASpot(surface.place, surface.facing, wide);
    float3 chosen = 0.0;
    float3 toward = 0.0;
    float far = 0.0;
    float strength = 0.0;
    float together = 0.0;

    for (uint turn = 0; turn < LIGHTS_WEIGHED; turn++)
    {
        Drawn drawn = drawnInTurn(turn, LIGHTS_WEIGHED, stands, chance);
        Offered offered = offeredByWhatWasDrawn(drawn, chance.two(), catching);
        float density = drawn.share * offered.densityOfASpot;
        float share = mirror.shareToward(offered.toward);

        if (density <= 0.0 || share <= 0.0)
        {
            continue;
        }

        float left = drawn.lamp == NO_LIGHT
            ? heededAsALight(drawn.share, offered.densityOfASpot, mirror.densityToward(offered.toward))
            : leftPastItsReach(lamps[drawn.lamp], offered.far);
        float3 light = offered.light * (share * left);
        float bright = luminance(light);

        together += bright / density;

        if (bright > 0.0 && chance.one() * together * density < bright)
        {
            chosen = light;
            strength = bright;
            toward = offered.toward;
            far = offered.far;
        }
    }

    return strength > 0.0
        ? chosen
            * (together / (float(LIGHTS_WEIGHED) * strength))
            * reachingTheLight(surface.leftToward(toward), toward, far, chance)
        : float3(0.0);
}

float4 followedFrom(uint2 pixel, float4 glimpse)
{
    float far = away[pixel];
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    Surface surface = surfaceAt(pixel, through * far);
    Mirror mirror = Mirror.of(surface, lobesOf(surface, -normalize(through)));

    if (mirror.shows <= 0.0 || surface.within)
    {
        return glimpse;
    }

    float left = mirror.shows - glimpse.a;
    float3 found = glimpse.rgb * glimpse.a;

    if (left > mirror.shows * (1.0 - WHOLLY_ANSWERED))
    {
        Chance chance = Chance.of(pixel, frame.index, STREAM_OF_THE_GLANCES);
        Mirrored mirrored = mirror.toward(frame.turns == 1, chance);
        Gaze gaze = Gaze.throughTheAir(
            surface.leftToward(mirrored.toward),
            mirrored.toward,
            frame.angleOfAPixel * far);

        float3 seen = mirrored.heeded > 0.0
            ? seenAlong<InAMirror, false>(
                InAMirror.toward(mirror, mirrored.toward),
                gaze,
                PANES_FOLLOWED_THROUGH,
                chance)
                * mirrored.heeded
            : float3(0.0);

        if (mirror.asksWhatGlows())
        {
            seen += sound(litByWhatGlows(mirror, frame.angleOfAPixel * far, chance), mirror.mostOfWhatGlows());
        }

        found += seen * left;
    }

    return float4(sound(found / mirror.shows, MOST_LIGHT), mirror.shows);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 size;

    mirrored.GetDimensions(size.x, size.y);

    if (any(thread.xy >= size))
    {
        return;
    }

    uint2 pixel = pixelFollowed(thread.xy, all(size == frame.size));

    mirrored[thread.xy] = away[pixel] > 0.0 ? followedFrom(pixel, glimpsed[pixel]) : float4(0.0);
}
