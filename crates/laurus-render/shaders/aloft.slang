import shared.air;
import shared.dome;
import shared.lofty;
import shared.shape;

static const float METRES_IN_A_KILOMETRE = 1000.0;
static const float EVENLY_AROUND = 1.0 / (4.0 * PI);

[[vk::binding(6, 0)]] RWTexture2D<float4> aloft;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint rows;

    aloft.GetDimensions(width, rows);

    if (thread.x >= width || thread.y > 0)
    {
        return;
    }

    Stood stood;

    stood.above = kilometresAloft(float(thread.x) / float(width - 1));
    stood.up = float3(0.0, 1.0, 0.0);

    Bands rayleigh = Bands(dome.rayleighLow, dome.rayleighHigh);
    Bands direct = passedToward(stood, dome.bodies[0].toward);
    float3 lost = dome.evenly.seen(rayleigh);
    float3 byTheAir = lost * dome.glow * AIR_LIT_BY_HALF_A_SKY;
    float3 byTheHaze = dome.mie * dome.glow * AIR_LIT_BY_HALF_A_SKY;

    for (uint body = 0; body < dome.shining; body++)
    {
        float3 toward = dome.bodies[body].toward;
        Bands from = around(stood, toward);

        if (body > 0)
        {
            from += passedToward(stood, toward) * EVENLY_AROUND;
        }

        byTheAir += dome.bodies[body].light.seen(from * rayleigh);
        byTheHaze += dome.bodies[body].light.seen(from) * dome.mie;
    }

    Spread light = dome.bodies[0].light;

    aloft[uint2(thread.x, 0)] = float4(max(light.seen(direct), 0.0), 1.0);
    aloft[uint2(thread.x, 1)] = float4(max(light.seen(direct * rayleigh), 0.0) / METRES_IN_A_KILOMETRE, 1.0);
    aloft[uint2(thread.x, 2)] = float4(max(byTheAir, 0.0) / METRES_IN_A_KILOMETRE, 1.0);
    aloft[uint2(thread.x, 3)] = float4(max(byTheHaze, 0.0) / METRES_IN_A_KILOMETRE, 1.0);
}
