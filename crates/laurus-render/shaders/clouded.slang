import shared.buffered;
import shared.cloud;
import shared.fog;
import shared.overcast;
import shared.veiled;
import shared.viewed;

[[vk::binding(44, 0)]] RWTexture2D<float4> seen;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 size;

    seen.GetDimensions(size.x, size.y);

    if (any(thread.xy >= size))
    {
        return;
    }

    uint2 pixel = pixelWhoseFogIsMet(thread.xy);
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = metresTo(pixel, through);

    if (away[pixel] > 0.0 && far <= crossingTheClouds(0.0, along, WITHOUT_END).near)
    {
        seen[thread.xy] = float4(0.0, 0.0, 0.0, HIDDEN);

        return;
    }

    Clouded clouded = cloudsBefore(along, far, jitterOf(thread.xy));

    seen[thread.xy] = toTheNearestHalf(float4(sound(clouded.light, MOST_LIGHT), clouded.passed));
}
