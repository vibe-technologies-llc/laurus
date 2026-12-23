import shared.buffered;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.mapped;
import shared.starlit;
import shared.viewed;
import shared.world;

[[vk::binding(20, 0)]] RWTexture2D<float4> light;
[[vk::binding(55, 0)]] RWTexture2D<float4> ahead;
[[vk::binding(56, 0)]] Texture2D<float4> beheld;

void lights<let STAINED : bool>(uint2 pixel)
{
    if (any(pixel >= frame.size))
    {
        return;
    }

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = away[pixel];
    float3 found;
    float3 mirrored = 0.0;

    if (far <= 0.0)
    {
        found = skyToward(along).rgb + sunToward(0.0, along);
        found = frame.clouds.there != 0 ? skyPastTheClouds(along, found) : found;
        found += shining.starry != 0 ? starsSeen(along, frame.angleOfAPixel) : float3(0.0);
    }
    else
    {
        Surface surface = surfaceAt(pixel, through * far);
        Lobes lobes = lobesOf(surface, -along);
        Surrounded around = fromAround(surface, lobes, length(surface.place));

        found = surface.glow + beheld[pixel].rgb
            + (isGrazedByTheSun(surface) ? float3(0.0) : fromTheSun<STAINED>(surface, lobes))
            + fromTheLamps<STAINED>(pixel, far, surface, lobes) + around.light;
        mirrored = around.ahead;
    }

    light[pixel] = float4(sound(found, MOST_LIGHT), 1.0);
    ahead[pixel] = float4(sound(mirrored, MOST_LIGHT), 1.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    lights<false>(thread.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void stainedMain(uint3 thread : SV_DispatchThreadID)
{
    lights<true>(thread.xy);
}
