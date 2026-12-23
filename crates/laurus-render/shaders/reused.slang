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
        Reservoir one = Reservoir.none();

        one.light = numberOf(drawn);
        one.at = packedChance(chance.two());

        float strength = wantedOfWhatWasDrawn(drawn, one.at, surface, lobes).strength;

        choosing.weighs(
            one,
            strength,
            drawn.share > 0.0 ? strength / (drawn.share * float(frame.candidates)) : 0.0,
            chance.one());
    }

    Reservoir best = choosing.settledAs(1.0);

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

Reservoir remembered(uint2 pixel, Surface surface, inout Chance chance, out uint index)
{
    if (reusing.remembers == 0 || !wasSeen(pixel, surface.facing, chance.two() - 0.5, index))
    {
        return Reservoir.none();
    }

    Reservoir last = before[index];

    last.holds(last.strength(), min(last.count(), MOST_REMEMBERED));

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
        held[index] = Reservoir.none();
        fresh[pixel] = 0.0;

        return;
    }

    Chance chance = Chance.of(pixel, frame.index, 2);
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    Surface surface = surfaceAt(pixel, through * far);
    Lobes lobes = lobesOf(surface, -normalize(through));
    float3 light;
    uint seenAt;
    Reservoir now = found(surface, lobes, chance, light);
    Reservoir last = remembered(pixel, surface, chance, seenAt);
    float together = now.count() + last.count();
    float nowStrength = now.weight > 0.0 ? now.strength() : 0.0;
    float lastStrength = wantedOf(last, surface, lobes).strength;
    float nowByThen = 0.0;
    float lastByThen = 0.0;

    if (last.count() > 0.0)
    {
        Surface then = asItWasSeen(surface, seenAt);
        Lobes lobesThen = lobesOf(then, lobes.from);

        nowByThen = last.count() * wantedOf(now, then, lobesThen).strength;
        lastByThen = last.count() * wantedOf(last, then, lobesThen).strength;
    }

    Choosing choosing = Choosing.nothing();

    choosing.weighs(
        now,
        nowStrength,
        heeded(now.count() * nowStrength, nowByThen) * nowStrength * now.weight,
        chance.one());
    choosing.weighs(
        last,
        lastStrength,
        heeded(lastByThen, now.count() * lastStrength) * lastStrength * last.weight,
        chance.one());

    held[index] = choosing.settledAs(together);
    fresh[pixel] = toTheNearestHalf(float4(sound(light, MOST_LIGHT), 1.0));
    tallysTheRays(pixel);
}
