import shared.aperture;
import shared.front;
import shared.viewed;

[[vk::binding(1, 0)]] Texture2D<float> away;
[[vk::binding(2, 0)]] Texture2D<float4> light;
[[vk::binding(3, 0)]] RWTexture2D<float4> focused;

[[vk::push_constant]] Aperture aperture;

static const float MOST_OF_A_HALF = 65504.0;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.shown))
    {
        return;
    }

    float2 at = (float2(pixel) + 0.5) * float2(frame.size) / float2(frame.shown);
    int2 traced = tracedFor(at, frame.jitter, frame.size);

    float blur = blurredBy(aperture, away[frontAbout(away, traced, frame.size)]);

    focused[pixel] = float4(min(light[pixel].rgb, MOST_OF_A_HALF), blur);
}
