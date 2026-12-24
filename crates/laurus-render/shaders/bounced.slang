import shared.bounce;
import shared.buffered;
import shared.chance;
import shared.filled;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.wanting;
import shared.world;

static const float FARTHEST_HIT = 1000.0;

[[vk::binding(17, 0)]] Texture2D<float4> metered;
[[vk::binding(18, 0)]] RWStructuredBuffer<Bounce> arrived;
[[vk::binding(20, 0)]] RWTexture2D<float4> fresh;
[[vk::binding(21, 0)]] RWTexture2D<float4> sharp;

struct Returned
{
    Bounce bounce;
    float3 light;
    float kept;
    float3 sharp;
    float far;
};

Returned returned<let LIGHT_SEEPS : bool>(uint instance, Surface surface, Lobes lobes, float far, inout Chance chance)
{
    Returned found;

    found.bounce = Bounce.none();
    found.light = 0.0;
    found.kept = 1.0;
    found.sharp = 0.0;
    found.far = FARTHEST_HIT;

    Scattered next = scattered(surface, lobes, chance);

    if (frame.bounces == 0 || all(next.weight <= 0.0))
    {
        found.bounce.holds(0.0, 1.0);

        return found;
    }

    float shown = shownBy(metered[uint2(0, 0)].g);
    float most = frame.brightest / max(shown, 1e-6);
    Ray ray = leaving(instance, surface, next, far);
    Along along = gatheredAlong<LIGHT_SEEPS>(ray, frame.bounces - (next.passesThrough ? 0 : 1), chance);

    found.far = min(along.far, FARTHEST_HIT);

    float3 light = sound(next.weight * along.light, MOST_LIGHT);
    float brightest = luminance(light);
    float kept = brightest > most ? most / brightest : 1.0;

    found.light = light;

    if (next.passesThrough)
    {
        found.sharp = light;
        found.far = surface.waved ? farThrough(found.far) : found.far;
        found.bounce.holds(0.0, 1.0);

        return found;
    }

    float3 arriving = sound(along.light * kept, MOST_LIGHT);

    found.kept = kept;

    if (mirrorsSharply(surface))
    {
        float scattered = luminance(softOf(lobes, next.toward) + dulledOf(lobes, next.toward));

        found.kept = lerp(1.0, kept, scattered / max(scattered + luminance(mirroredOf(lobes, next.toward)), 1e-9));
        found.sharp = arriving * mirroredOf(lobes, next.toward) / next.density;
    }

    found.bounce.place = ray.from + ray.along * along.far;
    found.bounce.weight = 1.0 / next.density;
    found.bounce.faces(along.facing);
    found.bounce.holds(arriving, 1.0);

    return found;
}

void bounces<let LIGHT_SEEPS : bool>(uint3 thread)
{
    uint2 pixel = pixelWhoseTurnItIs(thread.xy);

    if (any(pixel >= frame.size))
    {
        return;
    }

    takesItsTurnToTell(thread.xy);

    float far = away[pixel];
    Returned now;

    now.bounce = Bounce.none();
    now.light = 0.0;
    now.kept = 1.0;
    now.sharp = 0.0;
    now.far = FARTHEST_HIT;

    if (far > 0.0)
    {
        Chance chance = Chance.of(pixel, frame.index, 1);
        float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
        Surface surface = filledSurfaceAt(pixel, through * far);

        now = returned<LIGHT_SEEPS>(instanceSeenAt(pixel), surface, lobesOf(surface, -normalize(through)), far, chance);
    }

    arrived[pixel.y * frame.size.x + pixel.x] = now.bounce;
    fresh[pixel] = toTheNearestHalf(float4(sound(now.light * float(frame.turns), MOST_LIGHT), now.kept));
    sharp[pixel] = toTheNearestHalf(float4(sound(now.sharp, MOST_LIGHT), now.far));
    tallysTheRays(pixel);
    tellsWhatTheRaysMet();
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    bounces<false>(thread);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void seepingMain(uint3 thread : SV_DispatchThreadID)
{
    bounces<true>(thread);
}
