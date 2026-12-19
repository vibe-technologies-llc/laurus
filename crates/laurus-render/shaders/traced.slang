import shared.buffered;
import shared.chance;
import shared.filled;
import shared.fog;
import shared.viewed;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.world;

[[vk::binding(9, 0)]] Texture2D<float4> metered;
[[vk::binding(15, 0)]] RWTexture2D<float4> light;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = away[pixel];

    Chance chance = Chance.of(pixel, frame.index, 1);
    float shown = frame.index == 0 ? 1.0 : metered[uint2(0, 0)].r;
    float most = frame.brightest / max(shown, 1e-6);
    float metres = metresTo(pixel, through);
    float clear = clearOver(0.0, along, metres);
    float3 fog = 0.0;

    if (thereIsFog())
    {
        Glimpsed found = scatteredTowardTheEye(along, metres, frame.bounces, chance);

        fog = sound(found.straight + found.around, most) * (1.0 - clear);
    }

    if (far <= 0.0)
    {
        light[pixel] = float4(
            sound((skyToward(along) + sunToward(along)) * clear + fog, MOST_LIGHT),
            1.0);

        return;
    }

    Surface surface = filledSurfaceAt(pixel, through * far);
    Lobes lobes = lobesOf(surface, -along);
    float3 found = surface.glow + arrivingAt(surface, lobes, frame.candidates, chance);
    Scattered next = scattered(surface, lobes, chance);

    if (frame.bounces > 0 && any(next.weight > 0.0))
    {
        Ray ray = leaving(surface, next, far);
        uint bounces = frame.bounces - (next.passesThrough ? 0 : 1);

        found += sound(next.weight * gatheredAlong(ray, bounces, chance).light, most);
    }

    light[pixel] = float4(sound(found * clear + fog, MOST_LIGHT), 1.0);
}
