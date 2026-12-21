import shared.buffered;
import shared.viewed;

static const float HALF_OF_WHAT_IS_SEEN = 0.5;

[[vk::binding(20, 0)]] Texture2D<float4> light;
[[vk::binding(21, 0)]] Texture2D<float4> puffed;
[[vk::binding(22, 0)]] Texture2D<float4> puffsMoved;
[[vk::binding(23, 0)]] Texture2D<float4> motion;
[[vk::binding(24, 0)]] RWTexture2D<float4> mingled;
[[vk::binding(25, 0)]] RWTexture2D<float> awayNow;
[[vk::binding(26, 0)]] RWTexture2D<float4> motionNow;

public struct Mingling
{
    public uint halves;
};

[[vk::push_constant]] Mingling mingling;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float4 over = puffed[pixel];
    float4 moved = puffsMoved[pixel];
    float4 found = float4(sound(light[pixel].rgb * (1.0 - over.a) + over.rgb, MOST_LIGHT), 1.0);
    bool isMoved = moved.w > HALF_OF_WHAT_IS_SEEN;

    mingled[pixel] = over.a <= 0.0 && all(over.rgb <= 0.0)
        ? light[pixel]
        : mingling.halves != 0 ? toTheNearestHalf(found) : found;
    awayNow[pixel] = isMoved ? moved.z / moved.w : away[pixel];
    motionNow[pixel] = isMoved
        ? float4(moved.xyz / moved.w, 0.0)
        : motion[pixel];
}
