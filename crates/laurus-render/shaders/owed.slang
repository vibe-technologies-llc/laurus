import shared.beside;
import shared.buffered;
import shared.scattering;
import shared.shape;
import shared.viewed;

static const float KERNEL[3] = { 0.375, 0.25, 0.0625 };

struct Owing
{
    uint step;
};

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(22, 0)]] Texture2D<float4> whole;
[[vk::binding(23, 0)]] Texture2D<float4> owedBefore;
[[vk::binding(24, 0)]] RWTexture2D<float4> owed;
[[vk::push_constant]] Owing owing;

float4 cameAndKept(int2 pixel)
{
    return float4(
        whole[pixel].rg,
        luminance(scatteredLight[pixel].rgb),
        luminance(mirroredLight[pixel].rgb));
}

float4 gathered(int2 block)
{
    int2 middle = standsFor(block);
    Beside beside = Beside.at(middle, 1.0);
    float4 own = cameAndKept(middle);
    float4 sum = own;
    float together = 1.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = middle + int2(x, y);

            if ((x == 0 && y == 0) || any(at < 0) || any(at >= int2(frame.size)))
            {
                continue;
            }

            float near = x == 0 || y == 0 ? 0.5 : 0.25;
            Heard heard = beside.hears(at, cameAndKept(at), own.zw);

            sum += heard.cameAndKept * near;
            together += heard.share * near;
        }
    }

    return sum / together;
}

float4 widened(int2 block, int2 blocks)
{
    int step = int(owing.step);
    Beside beside = Beside.at(standsFor(block), float(step * 2));
    float4 own = owedBefore[block];
    float4 sum = own * KERNEL[0] * KERNEL[0];
    float together = KERNEL[0] * KERNEL[0];

    for (int y = -2; y <= 2; y++)
    {
        for (int x = -2; x <= 2; x++)
        {
            int2 at = block + int2(x, y) * step;

            if ((x == 0 && y == 0) || abs(x) + abs(y) > 2 || any(at < 0) || any(at >= blocks))
            {
                continue;
            }

            float near = KERNEL[abs(x)] * KERNEL[abs(y)];
            Heard heard = beside.hears(standsFor(at), owedBefore[at], own.zw);

            sum += heard.cameAndKept * near;
            together += heard.share * near;
        }
    }

    return sum / together;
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
        owed[block] = 0.0;

        return;
    }

    owed[block] = toTheNearestHalf(owing.step == 0 ? gathered(block) : widened(block, blocks));
}
