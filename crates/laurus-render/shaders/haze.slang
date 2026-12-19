import shared.air;
import shared.dome;
import shared.lofty;
import shared.shape;

static const uint STEPS_A_SLICE = 4;
static const float JUST_BEFORE_THE_EYE = 1e-3;

[[vk::binding(6, 0)]] RWTexture2D<float4> hazeLit;
[[vk::binding(7, 0)]] RWTexture2D<float4> hazeAhead;
[[vk::binding(8, 0)]] RWTexture2D<float4> hazeLost;

struct Marched
{
    Bands through;
    Bands lit[MOST_BODIES];
    Bands ahead;

    static Marched nowhere()
    {
        Marched marched;

        marched.through = 1.0;
        marched.lit = { Bands(0.0), Bands(0.0) };
        marched.ahead = 0.0;

        return marched;
    }

    [mutating]
    void goesOn(float3 along, float from, float step)
    {
        Stood stood = stoodAlong(dome.above, along, from + step * 0.5);
        Air air = airAt(stood.above);
        Bands left = passingThrough(air.taken, step);
        Bands held = through * heldWithin(air.taken, left);

        for (uint body = 0; body < dome.shining; body++)
        {
            float3 toward = dome.bodies[body].toward;
            float cosine = dot(along, toward);
            Bands direct = passedToward(stood, toward);

            lit[body] += held * (direct * air.rayleigh * airPhase(cosine)
                + around(stood, toward) * (air.rayleigh + air.mie));

            if (body == 0)
            {
                ahead += held * direct * air.mie;
            }
            else
            {
                lit[body] += held * direct * air.mie * miePhase(cosine);
            }
        }

        through *= left;
    }
};

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint rows;

    hazeLit.GetDimensions(width, rows);

    if (thread.x >= WAYS_AROUND_THE_HAZE || thread.y >= rows)
    {
        return;
    }

    float3 along = skyFrom(
        float2(float(thread.x) / float(WAYS_AROUND_THE_HAZE - 1), (float(thread.y) + 0.5) / float(rows)),
        dome.bodies[0].toward,
        dipOfTheHorizon(dome.above / dome.ground));
    Marched marched = Marched.nowhere();
    float reached = 0.0;

    for (uint slice = 0; slice < SLICES_OF_THE_HAZE; slice++)
    {
        float far = max(kilometresOfASlice(float(slice)), JUST_BEFORE_THE_EYE);
        float step = (far - reached) / float(STEPS_A_SLICE);

        for (uint index = 0; index < STEPS_A_SLICE; index++)
        {
            marched.goesOn(along, reached + step * float(index), step);
        }

        float3 left = leftOfWhite(marched.through);
        float3 lost = -log(max(left, 1e-6)) / far;
        float3 counted = countedOver(lost, far);
        float3 lit = (1.0 - left) * dome.glow * AIR_LIT_BY_HALF_A_SKY;

        for (uint body = 0; body < dome.shining; body++)
        {
            lit += dome.bodies[body].light.seen(marched.lit[body]);
        }

        uint2 at = uint2(thread.x + slice * WAYS_AROUND_THE_HAZE, thread.y);

        hazeLit[at] = float4(max(lit, 0.0) / counted, 1.0);
        hazeAhead[at] = float4(max(dome.bodies[0].light.seen(marched.ahead), 0.0) / counted, 1.0);
        hazeLost[at] = float4(lost, 1.0);
        reached = far;
    }
}
