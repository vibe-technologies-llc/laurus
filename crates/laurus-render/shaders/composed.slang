import shared.buffered;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(22, 0)]] RWTexture2D<float4> light;
[[vk::binding(23, 0)]] Texture2D<float4> sunReached;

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
    float3 found;

    if (far <= 0.0)
    {
        found = skyToward(along) + sunToward(along);
    }
    else
    {
        Surface surface = surfaceAt(pixel, through * far);

        Lobes lobes = lobesOf(surface, -along);

        found = surface.glow
            + sunReached[pixel].rgb * sunlightWithNothingInItsWay(lobes)
            + scatteredLight[pixel].rgb * diffuseShareOf(surface, -along)
            + mirroredLight[pixel].rgb * specularShareOf(surface, -along);
    }

    light[pixel] = toTheNearestHalf(float4(sound(found, MOST_LIGHT), 1.0));
}
