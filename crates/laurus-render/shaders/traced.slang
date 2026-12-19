import shared.chance;
import shared.viewed;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.world;

[[vk::binding(10, 0)]] Texture2D<float4> diffuse;
[[vk::binding(11, 0)]] Texture2D<float4> specular;
[[vk::binding(12, 0)]] Texture2D<float4> glow;
[[vk::binding(13, 0)]] Texture2D<float4> facing;
[[vk::binding(14, 0)]] Texture2D<float> away;
[[vk::binding(15, 0)]] RWTexture2D<float4> light;

float3 sound(float3 found)
{
    return all(isfinite(found)) ? clamp(found, 0.0, frame.brightest) : float3(0.0);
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

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = away[pixel];

    if (far <= 0.0)
    {
        light[pixel] = float4(sound(skyToward(along) + sunToward(along)), 1.0);

        return;
    }

    Chance chance = Chance.of(pixel, frame.index, 1);
    float4 packed = facing[pixel];
    float4 held = diffuse[pixel];
    float4 mirrored = specular[pixel];
    Surface surface;

    surface.place = through * far;
    surface.normal = unfolded(packed.xy);
    surface.facing = unfolded(packed.zw);
    surface.diffuse = held.rgb;
    surface.transmission = held.a;
    surface.specular = mirrored.rgb;
    surface.roughness = mirrored.a;
    surface.glow = glow[pixel].rgb;
    surface.bulge = glow[pixel].a;

    Lobes lobes = lobesOf(surface, -along);
    float3 found = surface.glow + arrivingAt(surface, lobes, frame.candidates, chance);
    Scattered next = scattered(surface, lobes, chance);

    if (frame.bounces > 0 && any(next.weight > 0.0))
    {
        Ray ray;

        ray.from = surface.leftFrom(next.passesThrough);
        ray.along = next.toward;
        ray.spread = frame.angleOfAPixel
            + (next.straight ? 0.0 : lobes.alpha * 0.25 + (next.rough ? 0.1 : 0.0));
        ray.width = frame.angleOfAPixel * far;
        ray.density = next.density;
        ray.straight = next.straight;
        found += next.weight * gatheredAlong(ray, frame.bounces - 1, chance);
    }

    light[pixel] = float4(sound(found), 1.0);
}
