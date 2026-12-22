import shared.scattering;
import shared.viewed;

static const float COVERS_WHAT_IS_BEHIND = 0.5;

[[vk::binding(20, 0)]] Texture2D<float> away;
[[vk::binding(21, 0)]] Texture2D<float4> motion;
[[vk::binding(22, 0)]] Texture2D<float4> passed;
[[vk::binding(23, 0)]] Texture2D<float4> glass;
[[vk::binding(24, 0)]] Texture2D<float4> glassMoved;
[[vk::binding(25, 0)]] RWTexture2D<float> awayOfTheFront;
[[vk::binding(26, 0)]] RWTexture2D<float4> motionOfTheFront;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float4 pane = glass[pixel];
    bool isCovered = pane.a > 0.0 && luminance(passed[pixel].rgb) < COVERS_WHAT_IS_BEHIND;

    awayOfTheFront[pixel] = isCovered ? pane.z : away[pixel];
    motionOfTheFront[pixel] = isCovered ? glassMoved[pixel] : motion[pixel];
}
