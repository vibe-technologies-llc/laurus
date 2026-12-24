import shared.scattering;
import shared.viewed;
import shared.withholding;

static const int CELLS_HEARD = 4;
static const uint WIDTHS = 3;
static const float SPREADS_OVER_CELLS[WIDTHS] = { 2.4, 1.2, 0.5 };
static const float FINDS_TO_BE_TRUSTED = 16.0;
static const float FINDS_TO_BE_HALF_BELIEVED = 32.0;
static const float MOST_TIMES_WHAT_IS_SHOWN = 32.0;

[[vk::binding(21, 0)]] StructuredBuffer<Withheld> withheld;
[[vk::binding(22, 0)]] RWTexture2D<float4> restored;

float findsAmong(Withheld sum)
{
    float together = luminance(sum.beyond);

    return sum.squares > 0.0 ? together * together / sum.squares : 0.0;
}

float3 timesWhatIsShown(Withheld sum)
{
    float finds = findsAmong(sum);
    float ofAll = luminance(sum.beyond) / max(luminance(sum.beyond + sum.shown), 1e-12);
    float wanted = FINDS_TO_BE_HALF_BELIEVED * ofAll * ofAll;
    float believed = finds * finds / max(finds * finds + wanted * wanted, 1e-12);

    return min(1.0 + sum.beyond * believed / max(sum.shown, 1e-12), MOST_TIMES_WHAT_IS_SHOWN);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 cells = cellsOver(frame.size);
    uint rung = thread.y / cells.y;

    if (thread.x >= cells.x || rung >= 2 * RUNGS)
    {
        return;
    }

    int2 cell = int2(thread.x, thread.y % cells.y);
    Withheld heard[WIDTHS];
    float together[WIDTHS];

    for (uint width = 0; width < WIDTHS; width++)
    {
        heard[width] = Withheld.nothing();
        together[width] = 0.0;
    }

    [loop]
    for (int y = -CELLS_HEARD; y <= CELLS_HEARD; y++)
    {
        [loop]
        for (int x = -CELLS_HEARD; x <= CELLS_HEARD; x++)
        {
            int2 at = cell + int2(x, y);

            if (any(at < 0) || any(at >= int2(cells)))
            {
                continue;
            }

            Withheld one = withheld[indexOf(at, rung, cells)];
            float apart = float(x * x + y * y);

            for (uint width = 0; width < WIDTHS; width++)
            {
                float spread = SPREADS_OVER_CELLS[width];
                float near = exp(-apart / (2.0 * spread * spread));

                heard[width].adds(one, near);
                together[width] += near;
            }
        }
    }

    float finds = findsAmong(heard[0]);
    float3 times = timesWhatIsShown(heard[0]);

    for (uint width = 1; width < WIDTHS; width++)
    {
        float expected = finds * together[width] / together[0];

        times = lerp(times, timesWhatIsShown(heard[width]), expected / (expected + FINDS_TO_BE_TRUSTED));
    }

    restored[thread.xy] = float4(times, any(heard[0].shown > 0.0) ? 1.0 : 0.0);
}
