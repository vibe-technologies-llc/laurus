import shared.front;
import shared.viewed;

static const float FARTHEST = 60000.0;

struct Striding
{
    float shuttered;
    float longest;
    float turning;
};

[[vk::binding(1, 0)]] Texture2D<float> away;
[[vk::binding(2, 0)]] Texture2D<float4> motion;
[[vk::binding(3, 0)]] RWTexture2D<float4> strode;
[[vk::push_constant]] Striding striding;

float2 turnedAt(float2 at)
{
    float4 before = mul(frame.clipFromWorldBefore, float4(throughPixel(at), 0.0));

    return before.w > 0.0
        ? (before.xy / before.w * 0.5 + 0.5) * float2(frame.size) - at
        : float2(0.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.shown))
    {
        return;
    }

    float2 grown = float2(frame.shown) / float2(frame.size);
    float2 at = (float2(pixel) + 0.5) / grown;
    int2 front = frontAbout(away, tracedFor(at, frame.jitter, frame.size), frame.size);
    float far = away[front];
    float2 moved = motion[front].xy;

    float2 byItself = moved - turnedAt(float2(front) + 0.5 - frame.jitter);

    if (dot(byItself, byItself) < dot(moved, moved))
    {
        moved = lerp(byItself, moved, striding.turning);
    }

    float2 smear = moved * grown * striding.shuttered;
    float long = length(smear);

    smear *= long > striding.longest ? striding.longest / long : 1.0;
    strode[pixel] = float4(smear, far > 0.0 ? min(far, FARTHEST) : FARTHEST, 0.0);
}
