import shared.bounce;
import shared.buffered;
import shared.chance;
import shared.lighting;
import shared.remembered;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const float MOST_REMEMBERED = 10.0;

struct Merged
{
    uint remembers;
};

[[vk::binding(17, 0)]] StructuredBuffer<Bounce> before;
[[vk::binding(18, 0)]] StructuredBuffer<Bounce> arrived;
[[vk::binding(19, 0)]] RWStructuredBuffer<Bounce> held;
[[vk::push_constant]] Merged merged;

Bounce remembered(uint2 pixel, Surface surface, inout Chance chance, out uint index)
{
    if (merged.remembers == 0
        || !wasSeen(pixel, surface.facing, chance.two() - 0.5, index))
    {
        return Bounce.none();
    }

    Bounce last = before[index];

    last.place -= frame.movedBy;
    last.holds(
        last.arriving() * (frame.exposure / frame.exposureBefore),
        min(last.count(), MOST_REMEMBERED));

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

    if (far <= 0.0)
    {
        held[index] = Bounce.none();

        return;
    }

    Chance chance = Chance.of(pixel, frame.index, 4);
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    Surface surface = surfaceAt(pixel, through * far);
    Lobes lobes = lobesOf(surface, -normalize(through));
    uint seenAt;
    Bounce now = hasItsTurn(pixel) ? arrived[index] : Bounce.none();
    Bounce last = remembered(pixel, surface, chance, seenAt);
    float together = now.count() + last.count();
    float nowStrength = strengthOf(now, surface, lobes);
    float lastStrength = strengthOf(last, surface, lobes);
    float nowByThen = 0.0;
    float lastByThen = 0.0;

    if (last.count() > 0.0)
    {
        Surface then = asItWasSeen(surface, seenAt);
        Lobes lobesThen = lobesOf(then, lobes.from);

        nowByThen = last.count() * strengthOf(now, then, lobesThen);
        lastByThen = last.count() * strengthOf(last, then, lobesThen);
    }

    Merging merging = Merging.nothing();

    merging.weighs(
        now,
        nowStrength,
        heeded(now.count() * nowStrength, nowByThen) * nowStrength * now.weight,
        chance.one());
    merging.weighs(
        last,
        lastStrength,
        heeded(lastByThen, now.count() * lastStrength) * lastStrength * last.weight,
        chance.one());

    held[index] = merging.settledAs(together);
}
