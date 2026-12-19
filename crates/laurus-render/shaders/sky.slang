import shared.air;
import shared.dome;
import shared.lofty;
import shared.shape;
import shared.stars;

static const uint STEPS = 40;

struct Doming
{
    uint layers;
};

[[vk::binding(6, 0)]] RWTexture2D<float4> sky;
[[vk::push_constant]] Doming doming;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint width;
    uint height;

    sky.GetDimensions(width, height);

    if (thread.x >= width || thread.y >= height)
    {
        return;
    }

    bool isOfTheEye = doming.layers == 0;
    uint rows = isOfTheEye ? height : height / doming.layers;
    float above = isOfTheEye ? dome.above : kilometresOfALayer(float(thread.y / rows));
    float3 along = skyFrom(
        (float2(thread.x, thread.y % rows) + 0.5) / float2(width, rows),
        dome.bodies[0].toward,
        dipOfTheHorizon(above / dome.ground));
    bool grounded = strikesTheGround(above, along.y);
    float far = grounded ? toTheGround(above, along.y) : toTheEdge(above, along.y);
    Bands through = 1.0;
    Bands light[MOST_BODIES] = { Bands(0.0), Bands(0.0) };
    float before = 0.0;

    for (uint index = 0; index < STEPS; index++)
    {
        float share = float(index + 1) / float(STEPS);
        float reached = far * share * share;
        float step = reached - before;
        Stood stood = stoodAlong(above, along, before + step * 0.5);
        Air air = airAt(stood.above);
        Bands left = passingThrough(air.taken, step);
        Bands held = through * heldWithin(air.taken, left);

        for (uint body = 0; body < dome.shining; body++)
        {
            float3 toward = dome.bodies[body].toward;
            float cosine = dot(along, toward);

            light[body] += held * (passedToward(stood, toward)
                    * (air.rayleigh * airPhase(cosine) + air.mie * miePhase(cosine))
                + around(stood, toward) * (air.rayleigh + air.mie));
        }

        through *= left;
        before = reached;
    }

    float3 left = leftOfWhite(through);
    float3 found = (1.0 - left) * dome.glow * AIR_LIT_BY_HALF_A_SKY;

    if (grounded)
    {
        Stood stood = stoodAlong(above, along, far);

        stood.above = 0.0;

        for (uint body = 0; body < dome.shining; body++)
        {
            float3 toward = dome.bodies[body].toward;

            light[body] += through * dome.reflectance
                * (passedToward(stood, toward) * (max(dot(stood.up, toward), 0.0) / PI)
                    + around(stood, toward));
        }

        found += left * dome.glow * dome.reflectance;
    }
    else
    {
        float3 starry = dome.glow * (1.0 + bandOfStars(along, dome.poleOfTheBand, dome.middleOfTheBand));

        found += left * (starry + (isOfTheEye ? float3(0.0) : dome.faintestStar * MEAN_OF_THE_STARS));
    }

    for (uint body = 0; body < dome.shining; body++)
    {
        found += dome.bodies[body].light.seen(light[body]);
    }

    sky[thread.xy] = float4(max(found, 0.0), grounded ? 0.0 : left.g);
}
