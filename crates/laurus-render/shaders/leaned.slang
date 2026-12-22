import shared.beside;
import shared.buffered;
import shared.remembered;
import shared.shape;
import shared.viewed;

static const float KERNEL[3] = { 0.375, 0.25, 0.0625 };
static const float SHARE_OF_A_FRAME = 1.0 / 32.0;
static const float MOST_OF_A_PIXEL = 1000.0;
static const float MOST_OVER_WHAT_WAS = 16.0;

struct Leaning
{
    uint step;
    uint remembers;
};

[[vk::binding(20, 0)]] Texture2D<float4> leaning;
[[vk::binding(21, 0)]] Texture2D<float4> leanedBefore;
[[vk::binding(22, 0)]] RWTexture2D<float4> leaned;
[[vk::push_constant]] Leaning told;

float4 heldTo(float4 found, float most)
{
    return found * min(1.0, most / max(found.w, 1e-6));
}

float4 gathered(int2 block)
{
    int2 middle = standsFor(block);
    Beside beside = Beside.at(middle, 1.0);
    float4 sum = 0.0;
    float together = 0.0;
    float4 past = 0.0;
    uint index;

    if (told.remembers != 0 && wasSeen(uint2(middle), beside.plane, float2(0.0), index))
    {
        past = leanedBefore[int2(index % frame.sizeBefore.x, index / frame.sizeBefore.x) / 2]
            * (frame.exposure / frame.exposureBefore);
    }

    float most = past.w > 0.0
        ? min(past.w * MOST_OVER_WHAT_WAS / SHARE_OF_A_FRAME, MOST_OF_A_PIXEL)
        : MOST_OF_A_PIXEL;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = middle + int2(x, y);

            if (any(at < 0) || any(at >= int2(frame.size)))
            {
                continue;
            }

            float share = beside.isOneWith(at);

            sum += heldTo(leaning[at], most) * share;
            together += share;
        }
    }

    return past * (1.0 - SHARE_OF_A_FRAME) + sum / max(together, 1e-3) * SHARE_OF_A_FRAME;
}

float4 widened(int2 block, int2 blocks)
{
    int step = int(told.step);
    Beside beside = Beside.at(standsFor(block), float(step * 2));
    float4 sum = 0.0;

    for (int y = -2; y <= 2; y++)
    {
        for (int x = -2; x <= 2; x++)
        {
            int2 at = block + int2(x, y) * step;

            if (abs(x) + abs(y) > 2 || any(at < 0) || any(at >= blocks))
            {
                continue;
            }

            sum += leaning[at] * (KERNEL[abs(x)] * KERNEL[abs(y)] * beside.isOneWith(standsFor(at)));
        }
    }

    return sum;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    int2 block = int2(thread.xy);
    int2 blocks = (int2(frame.size) + 1) / 2;

    if (any(block >= blocks))
    {
        return;
    }

    if (away[standsFor(block)] <= 0.0)
    {
        leaned[block] = 0.0;

        return;
    }

    leaned[block] = toTheNearestHalf(told.step == 0 ? gathered(block) : widened(block, blocks));
}
