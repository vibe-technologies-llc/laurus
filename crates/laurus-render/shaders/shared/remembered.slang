module remembered;

import shared.shape;
import shared.viewed;

static const float ALIKE = 0.9;
static const float AS_FAR = 0.05;

[[vk::binding(9, 0)]] public Texture2D<float4> motion;
[[vk::binding(15, 0)]] public Texture2D<float4> facingBefore;
[[vk::binding(16, 0)]] public Texture2D<float> awayBefore;

public bool wasSeen(uint2 pixel, float3 turned, float2 aside, out uint index)
{
    float4 moved = motion[pixel];
    float2 was = float2(pixel) + 0.5 + moved.xy + aside;

    index = 0;

    if (any(was < 0.0) || any(was >= float2(frame.size)))
    {
        return false;
    }

    uint2 at = uint2(was);
    float far = awayBefore[at];

    index = at.y * frame.size.x + at.x;

    return far > 0.0
        && abs(far - moved.z) <= AS_FAR * moved.z
        && dot(unfolded(facingBefore[at].zw), turned) >= ALIKE;
}
