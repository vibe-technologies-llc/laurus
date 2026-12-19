import shared.buffered;
import shared.chance;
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

    if (far <= 0.0)
    {
        light[pixel] = float4(sound(skyToward(along) + sunToward(along), MOST_LIGHT), 1.0);

        return;
    }

    Chance chance = Chance.of(pixel, frame.index, 1);
    Surface surface = surfaceAt(pixel, through * far);
    Lobes lobes = lobesOf(surface, -along);
    float3 found = surface.glow + arrivingAt(surface, lobes, frame.candidates, chance);
    Scattered next = scattered(surface, lobes, chance);

    if (frame.bounces > 0 && any(next.weight > 0.0))
    {
        Ray ray = leaving(surface, lobes, next, far);
        float shown = frame.index == 0 ? 1.0 : metered[uint2(0, 0)].r;
        float most = frame.brightest / max(shown, 1e-6);

        found += sound(next.weight * gatheredAlong(ray, frame.bounces - 1, chance).light, most);
    }

    light[pixel] = float4(sound(found, MOST_LIGHT), 1.0);
}
