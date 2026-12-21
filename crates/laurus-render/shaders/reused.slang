import shared.drawing;
import shared.buffered;
import shared.chance;
import shared.lighting;
import shared.remembered;
import shared.reservoir;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const float MOST_REMEMBERED = 20.0;

struct Reusing
{
    uint remembers;
};

[[vk::binding(17, 0)]] StructuredBuffer<Reservoir> before;
[[vk::binding(18, 0)]] RWStructuredBuffer<Reservoir> held;
[[vk::binding(19, 0)]] RWTexture2D<float4> fresh;
[[vk::push_constant]] Reusing reusing;

Reservoir found(Surface surface, Lobes lobes, inout Chance chance, out float3 light)
{
    light = 0.0;

    Choosing choosing = Choosing.nothing();

    for (uint candidate = 0; candidate < frame.candidates; candidate++)
    {
        Drawn drawn = drawnInTurn(candidate, frame.candidates, surface.stands(), chance);
        Reservoir one;

        one.light = numberOf(drawn);
        one.at = packedChance(chance.two());
        one.weight = 0.0;
        one.count = 1.0;

        float strength = wantedOfWhatWasDrawn(drawn, one.at, surface, lobes).strength;

        choosing.weighs(
            one,
            strength,
            drawn.share > 0.0 ? strength / drawn.share : 0.0,
            1.0,
            chance.one());
    }

    Reservoir best = choosing.settledOver(float(frame.candidates));

    best.count = 1.0;

    if (best.weight <= 0.0)
    {
        return best;
    }

    Wanted wanted = wantedOf(best, surface, lobes);
    float3 reached = reachingTheLight(
        surface.leftToward(wanted.toward),
        wanted.toward,
        wanted.far,
        chance);

    light = wanted.light * scatteredBy(lobes, wanted.toward) * best.weight * reached;
    best.weight = any(reached > 0.0) ? best.weight : 0.0;

    return best;
}

Reservoir remembered(uint2 pixel, Surface surface, inout Chance chance)
{
    uint index;

    if (reusing.remembers == 0 || !wasSeen(pixel, surface.facing, chance.two() - 0.5, index))
    {
        return Choosing.nothing().chosen;
    }

    Reservoir last = before[index];

    last.count = min(last.count, MOST_REMEMBERED);

    return last;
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

    uint index = pixel.y * frame.size.x + pixel.x;
    float far = away[pixel];

    if (far <= 0.0 || frame.lights == 0)
    {
        held[index] = Choosing.nothing().chosen;
        fresh[pixel] = 0.0;

        return;
    }

    Chance chance = Chance.of(pixel, frame.index, 2);
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    Surface surface = surfaceAt(pixel, through * far);
    Lobes lobes = lobesOf(surface, -normalize(through));
    Choosing choosing = Choosing.nothing();
    float3 light;
    Reservoir both[2] = { found(surface, lobes, chance, light), remembered(pixel, surface, chance) };

    for (uint one = 0; one < 2; one++)
    {
        float strength = wantedOf(both[one], surface, lobes).strength;

        choosing.weighs(
            both[one],
            strength,
            strength * both[one].weight * both[one].count,
            both[one].count,
            chance.one());
    }

    held[index] = choosing.settledOver(choosing.count);
    fresh[pixel] = toTheNearestHalf(float4(sound(light, MOST_LIGHT), 1.0));
    tallysTheRays(pixel);
}
