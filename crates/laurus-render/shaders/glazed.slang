import shared.buffered;
import shared.layered;
import shared.lighting;
import shared.resolving;
import shared.shape;
import shared.viewed;
import shared.wanting;
import shared.world;

[[vk::binding(9, 0)]] Texture2D<uint2> seen;
[[vk::binding(18, 0)]] RWTexture2D<uint2> behind;
[[vk::binding(19, 0)]] RWTexture2D<float4> shares;
[[vk::binding(20, 0)]] RWTexture2D<float4> passed;
[[vk::binding(21, 0)]] RWTexture2D<float4> glass;
[[vk::binding(22, 0)]] RWTexture2D<float4> glassMoved;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    uint2 found = seen[pixel];
    float2 at = float2(pixel) + 0.5 - frame.jitter;
    float3 along = throughPixel(at);
    Layers layers = Layers.noneBefore(found);

    if (mayBeGlazed(found))
    {
        takesItsTurnToTell(pixel);
        layers = layersBefore(pixel, found, at, along);
    }

    if (!layers.isGlazed)
    {
        behind[pixel] = found;
        shares[pixel] = 0.0;
        passed[pixel] = 1.0;
        glass[pixel] = 0.0;
        glassMoved[pixel] = 0.0;

        return;
    }

    Covered front = coveredBy<false>(layers.front, at, along);

    behind[pixel] = layers.behind;
    shares[pixel] = toTheNearestHalf(float4(layers.scatters, layers.mirrors));
    passed[pixel] = toTheNearestHalf(float4(layers.passed, 1.0));
    glass[pixel] = float4(folded(front.surface.facing), dot(front.surface.place, frame.forward), 1.0);
    glassMoved[pixel] = float4(front.moved(layers.front.y, at), 0.0);
    tallysTheRays(pixel);
}
